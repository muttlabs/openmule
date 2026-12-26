//! Payload codecs for the eD2K messages openmule speaks (server TCP/UDP and
//! client↔client). Pure functions: payload bytes in, typed values out.
//! Layouts follow eMule's `ServerSocket.cpp`, `BaseClient.cpp`,
//! `DownloadClient.cpp`, `UploadClient.cpp` and `ListenSocket.cpp`.

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4};

use crate::io::{Reader, Writer};
use crate::opcodes::{client, emule, ft, proto, server, server_udp};
use crate::packet::Packet;
use crate::tag::{self, Form, Tag, TagValue};
use crate::{Error, Md4Hash, OLD_MAX_FILE_SIZE, PARTSIZE, Result};

/// Client tag IDs (`CT_*`).
pub mod ct {
    pub const NAME: u8 = 0x01;
    pub const PORT: u8 = 0x0F;
    pub const VERSION: u8 = 0x11;
    pub const SERVER_FLAGS: u8 = 0x20;
    pub const EMULE_UDPPORTS: u8 = 0xF9;
    pub const EMULE_MISCOPTIONS1: u8 = 0xFA;
    pub const EMULE_VERSION: u8 = 0xFB;
    pub const EMULE_BUDDYIP: u8 = 0xFC;
    pub const EMULE_BUDDYUDP: u8 = 0xFD;
    pub const EMULE_MISCOPTIONS2: u8 = 0xFE;
    /// The client's IPv6 address, 16 raw bytes in a hash tag (eMuleAI, emule-qt, aMule).
    pub const MOD_IP_V6: u8 = 0xAE;
    /// The mod's name, e.g. "MorphXT v12.7" (`CT_MOD_VERSION`).
    pub const MOD_VERSION: u8 = 0x55;
    /// Extra capability bits (`CT_MOD_MISCOPTIONS`); `0x02` uTP and `0x10` QUIC NAT-T.
    pub const MOD_MISCOPTIONS: u8 = 0xAA;
}

/// Server capability flags we send at login (`SRVCAP_*`).
pub mod srvcap {
    pub const ZLIB: u32 = 0x0001;
    pub const NEWTAGS: u32 = 0x0008;
    pub const UNICODE: u32 = 0x0010;
    pub const LARGEFILES: u32 = 0x0100;
    pub const SUPPORTCRYPT: u32 = 0x0200;
    /// NAT callback (`OP_NAT_CALLBACKREQUEST`): we take forwarded LowID endpoints.
    pub const NAT_CALLBACK: u32 = 0x1000;
    /// ed2k-server hole-punch extension: wake us, and we answer with a fresh keepalive.
    pub const WAKE_KEEPALIVE: u32 = 0x0010_0000;
}

/// Server TCP flags received in `IDCHANGE` (`SRV_TCPFLG_*`).
pub mod srvflag {
    pub const COMPRESSION: u32 = 0x0001;
    pub const NEWTAGS: u32 = 0x0008;
    pub const UNICODE: u32 = 0x0010;
    pub const LARGEFILES: u32 = 0x0100;
    pub const TCPOBFUSCATION: u32 = 0x0400;
    /// Sends IPv6 sources (the `0xFFFFFFFF` sentinel) to clients that give an IPv6.
    pub const IPV6: u32 = 0x4000;
    /// Takes `OP_IPV6_UPDATE`; trusted only with `IPV6` (alone it means something else).
    pub const IPV6_UPDATE: u32 = 0x8000;
    /// Dials the IPv6 we send before publishing it and reports `IPV6_STATUS`.
    pub const IPV6_PROBE: u32 = 0x0040_0000;
    /// Coordinates hole punches between two LowIDs (`OP_LOWID_HOLEPUNCH_*`).
    pub const LOWID_HOLEPUNCH: u32 = 0x0002_0000;
    /// Relays NAT callbacks (proved only by a 24-byte `IDCHANGE` answering our opt-in).
    pub const NAT_CALLBACK: u32 = 0x1000;
    /// Wakes a hole-punch target and waits for its fresh keepalive (ed2k-server 0.9.85).
    pub const PUNCH_WAKE: u32 = 0x0010_0000;
}

/// Server UDP flags from `OP_GLOBSERVSTATRES` (`SRV_UDPFLG_*`).
pub mod udpflag {
    pub const EXT_GETSOURCES: u32 = 0x0001;
    pub const EXT_GETFILES: u32 = 0x0002;
    pub const EXT_GETSOURCES2: u32 = 0x0020;
    pub const LARGEFILES: u32 = 0x0100;
    pub const UDPOBFUSCATION: u32 = 0x0200;
    pub const TCPOBFUSCATION: u32 = 0x0400;
    /// Takes NAT callbacks from clients logged in elsewhere (ed2k-server 0.9.86); also
    /// the wake keepalive.
    pub const FOREIGN_NAT_CALLBACK: u32 = 0x0010_0000;
}

/// eD2K protocol version sent in hellos and logins.
pub const EDONKEY_VERSION: u32 = 0x3C;
/// Compatible-client ID openmule announces in `CT_EMULE_VERSION`
/// (eMule 0, aMule 3, ...; 0x6F = 'o' is unassigned upstream).
pub const OPENMULE_CLIENT_ID: u32 = 0x6F;
/// IDs below this are LowIDs (firewalled clients).
pub const LOW_ID_LIMIT: u32 = 0x0100_0000;
/// Source ID that means "no IPv4: the record carries an IPv6 instead".
pub const IPV6_SENTINEL: u32 = 0xFFFF_FFFF;

/// A global unicast IPv6 (2000::/3, not the documentation range): the only kind worth
/// advertising or dialing.
pub fn is_global_v6(ip: &Ipv6Addr) -> bool {
    let s = ip.segments();
    s[0] & 0xE000 == 0x2000 && !(s[0] == 0x2001 && s[1] == 0x0DB8)
}

fn v6_tag(ip: Ipv6Addr) -> Tag {
    Tag::id(ct::MOD_IP_V6, TagValue::Hash(Md4Hash(ip.octets())))
}

fn tag_v6(tags: &[Tag]) -> Option<Ipv6Addr> {
    match tags
        .iter()
        .find(|t| t.id_of() == Some(ct::MOD_IP_V6))?
        .value
    {
        TagValue::Hash(h) => Some(Ipv6Addr::from(h.0)).filter(is_global_v6),
        _ => None,
    }
}

/// A server- or peer-assigned client ID: HighIDs are the IPv4 address.
pub fn is_low_id(id: u32) -> bool {
    id < LOW_ID_LIMIT
}
pub fn id_to_ip(id: u32) -> Ipv4Addr {
    Ipv4Addr::from(id.to_le_bytes())
}
pub fn ip_to_id(ip: Ipv4Addr) -> u32 {
    u32::from_le_bytes(ip.octets())
}

fn tag_u64(tags: &[Tag], id: u8) -> Option<u64> {
    tags.iter()
        .find(|t| t.id_of() == Some(id))
        .and_then(Tag::as_u64)
}
fn tag_str(tags: &[Tag], id: u8) -> Option<&str> {
    tags.iter()
        .find(|t| t.id_of() == Some(id))
        .and_then(Tag::as_str)
}

/// File size from tags: 64-bit `FILESIZE`, or `FILESIZE` + `FILESIZE_HI`.
pub fn tags_file_size(tags: &[Tag]) -> Option<u64> {
    let lo = tag_u64(tags, ft::FILESIZE)?;
    Some(tag_u64(tags, ft::FILESIZE_HI).unwrap_or(0) << 32 | lo)
}

fn size_tags(size: u64, large_ok: bool) -> Vec<Tag> {
    if size <= u64::from(u32::MAX) {
        vec![Tag::id(ft::FILESIZE, TagValue::U32(size as u32))]
    } else if large_ok {
        vec![Tag::id(ft::FILESIZE, TagValue::U64(size))]
    } else {
        vec![
            Tag::id(ft::FILESIZE, TagValue::U32(size as u32)),
            Tag::id(ft::FILESIZE_HI, TagValue::U32((size >> 32) as u32)),
        ]
    }
}

/// eD2K file type string for a file name, as used in `FT_FILETYPE` and searches.
pub fn file_type(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mp3" | "flac" | "ogg" | "wav" | "m4a" | "aac" | "opus" | "wma" | "ape" => "Audio",
        "avi" | "mkv" | "mp4" | "mpg" | "mpeg" | "mov" | "wmv" | "webm" | "ogm" | "m4v" | "flv"
        | "ts" | "divx" => "Video",
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" => "Image",
        "pdf" | "epub" | "doc" | "docx" | "txt" | "odt" | "rtf" | "mobi" | "djvu" | "cbr"
        | "cbz" => "Doc",
        "exe" | "msi" | "dmg" | "apk" | "deb" | "rpm" | "appimage" => "Pro",
        "iso" | "img" | "bin" | "cue" | "nrg" => "Iso",
        "zip" | "rar" | "7z" | "gz" | "bz2" | "xz" | "tar" | "zst" => "Arc",
        "emulecollection" => "EmuleCollection",
        _ => "",
    }
}

// ---------------------------------------------------------------- hello

/// Capabilities we announce in hellos (kept minimal and truthful).
#[derive(Debug, Clone)]
pub struct HelloInfo {
    pub user_hash: Md4Hash,
    pub client_id: u32,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub kad_udp_port: u16,
    pub nick: String,
    pub server: (Ipv4Addr, u16),
    /// eMule-style version: (major, minor, update).
    pub version: (u32, u32, u32),
    /// We have an RSA identity (Secure User Identification v1 + v2).
    pub secure_ident: bool,
    /// We refuse connections without the crypt layer.
    pub crypt_required: bool,
    /// Our IPv6 address, when we advertise one.
    pub ipv6: Option<Ipv6Addr>,
    /// We are firewalled and take QUIC NAT-T streams.
    pub natt: bool,
    /// We take NAT callbacks and wakes from servers (login opt-in).
    pub nat_callback: bool,
    /// Nobody may see the list of our shared files.
    pub hide_shares: bool,
}

impl HelloInfo {
    fn tags(&self) -> Vec<Tag> {
        let udp = u32::from(self.kad_udp_port) << 16 | u32::from(self.udp_port);
        // MiscOptions1: AICH, unicode, comments v1, shared files hidden or not, and UDP reasks
        // (version 4) when we have a UDP port. Everything else (compression, SX1,
        // extended requests, multipacket) is announced as unsupported so peers fall back
        // to the plain request sequence.
        let udp_ver = if self.udp_port != 0 { 4 << 24 } else { 0 };
        let sui = if self.secure_ident { 3 << 16 } else { 0 };
        // AICH (version 1) lets peers repair our corrupt parts and us theirs.
        let misc1 = 1 << 29 | 1 << 28 | udp_ver | sui | 1 << 4 | u32::from(self.hide_shares) << 2;
        // MiscOptions2: chat captchas, SX2, crypt layer supported + requested (+ required),
        // large files, Kad version.
        let required = if self.crypt_required { 1 << 9 } else { 0 };
        let misc2 = 1 << 11 | 1 << 10 | required | 1 << 8 | 1 << 7 | 1 << 4 | 0x0A;
        let (ma, mi, up) = self.version;
        let ver = OPENMULE_CLIENT_ID << 24 | ma << 17 | mi << 10 | up << 7;
        let mut tags = vec![
            Tag::id(ct::NAME, TagValue::Str(self.nick.clone())),
            Tag::id(ct::VERSION, TagValue::U32(EDONKEY_VERSION)),
            Tag::id(ct::EMULE_UDPPORTS, TagValue::U32(udp)),
            Tag::id(ct::EMULE_MISCOPTIONS1, TagValue::U32(misc1)),
            Tag::id(ct::EMULE_MISCOPTIONS2, TagValue::U32(misc2)),
            Tag::id(ct::EMULE_VERSION, TagValue::U32(ver)),
        ];
        tags.extend(self.ipv6.map(v6_tag));
        tags
    }

    /// `OP_HELLO` (with the leading hash-length byte) or `OP_HELLOANSWER`.
    pub fn packet(&self, answer: bool) -> Packet {
        let mut w = Writer::new();
        if !answer {
            w.u8(16);
        }
        w.bytes(&self.user_hash.0)
            .u32(self.client_id)
            .u16(self.tcp_port);
        let mut tags = self.tags();
        if self.natt {
            // eMuleAI asks for a file over a NAT-T stream only from a peer that declares it
            // (0x02 uTP, 0x10 QUIC), and wants a mod name next to the bits.
            tags.push(Tag::id(ct::MOD_MISCOPTIONS, TagValue::U32(0x12)));
            let (ma, mi, up) = self.version;
            let name = format!("openmule {ma}.{mi}.{up}");
            tags.push(Tag::id(ct::MOD_VERSION, TagValue::Str(name)));
        }
        tag::write_list_u32(&mut w, &tags, Form::File).expect("small tags");
        w.bytes(&self.server.0.octets()).u16(self.server.1);
        let op = if answer {
            client::HELLOANSWER
        } else {
            client::HELLO
        };
        Packet::new(proto::EDONKEY, op, w.into_inner())
    }
}

/// What a peer told us in its hello.
#[derive(Debug, Clone, Default)]
pub struct PeerHello {
    pub user_hash: Md4Hash,
    pub client_id: u32,
    pub tcp_port: u16,
    pub nick: String,
    pub udp_port: u16,
    pub kad_udp_port: u16,
    pub misc1: u32,
    pub misc2: u32,
    pub emule_version: u32,
    pub server: Option<(Ipv4Addr, u16)>,
    pub buddy: Option<(Ipv4Addr, u16)>,
    /// The global IPv6 the peer advertises.
    pub ipv6: Option<Ipv6Addr>,
    /// The eMule mod the peer runs, if it says.
    pub mod_name: String,
    /// `CT_MOD_MISCOPTIONS`: `0x02` uTP and `0x10` QUIC NAT-T.
    pub mod_misc: u32,
}

impl PeerHello {
    pub fn decode(payload: &[u8], answer: bool) -> Result<Self> {
        let mut r = Reader::new(payload);
        if !answer && r.u8()? != 16 {
            return Err(Error::Invalid("hello hash size"));
        }
        let user_hash = Md4Hash(r.array()?);
        let client_id = r.u32()?;
        let tcp_port = r.u16()?;
        let tags = tag::read_list_u32(&mut r)?;
        let server = (r.remaining() >= 6)
            .then(|| -> Result<_> { Ok((Ipv4Addr::from(r.array::<4>()?), r.u16()?)) });
        let udp = tag_u64(&tags, ct::EMULE_UDPPORTS).unwrap_or(0) as u32;
        let buddy = tag_u64(&tags, ct::EMULE_BUDDYIP)
            .zip(tag_u64(&tags, ct::EMULE_BUDDYUDP))
            .map(|(ip, port)| (id_to_ip(ip as u32), port as u16));
        Ok(Self {
            user_hash,
            client_id,
            tcp_port,
            nick: tag_str(&tags, ct::NAME).unwrap_or_default().to_owned(),
            udp_port: udp as u16,
            kad_udp_port: (udp >> 16) as u16,
            misc1: tag_u64(&tags, ct::EMULE_MISCOPTIONS1).unwrap_or(0) as u32,
            misc2: tag_u64(&tags, ct::EMULE_MISCOPTIONS2).unwrap_or(0) as u32,
            emule_version: tag_u64(&tags, ct::EMULE_VERSION).unwrap_or(0) as u32,
            server: server.transpose()?,
            buddy,
            ipv6: tag_v6(&tags),
            mod_name: tag_str(&tags, ct::MOD_VERSION)
                .unwrap_or_default()
                .to_owned(),
            mod_misc: tag_u64(&tags, ct::MOD_MISCOPTIONS).unwrap_or(0) as u32,
        })
    }
    /// The peer serves NAT-T streams (uTP or QUIC).
    pub fn declares_natt(&self) -> bool {
        self.mod_misc & 0x12 != 0
    }
    pub fn supports_large_files(&self) -> bool {
        self.misc2 >> 4 & 1 == 1
    }
    pub fn supports_sx2(&self) -> bool {
        self.misc2 >> 10 & 1 == 1
    }
    pub fn supports_ext_multipacket(&self) -> bool {
        self.misc2 >> 5 & 1 == 1
    }
    pub fn supports_crypt(&self) -> bool {
        self.misc2 >> 7 & 1 == 1
    }
    pub fn supports_aich(&self) -> bool {
        self.misc1 >> 29 & 1 == 1
    }
    pub fn udp_version(&self) -> u32 {
        self.misc1 >> 24 & 0xF
    }
    /// Secure User Identification support: bit 0 = v1, bit 1 = v2.
    pub fn secure_ident(&self) -> u32 {
        self.misc1 >> 16 & 0xF
    }
    /// Human-readable client software, e.g. "eMule 0.72", "aMule 3.2.0".
    pub fn software(&self) -> String {
        let v = self.emule_version;
        if v == 0 {
            return "eDonkey-compatible".into();
        }
        let (id, ma, mi, up) = (v >> 24, v >> 17 & 0x7F, v >> 10 & 0x7F, v >> 7 & 0x7);
        let name = match id {
            0 => "eMule",
            3 => "aMule",
            OPENMULE_CLIENT_ID => "openmule",
            4 => "Shareaza",
            10 => "MLDonkey",
            _ => "eMule-compatible",
        };
        if id == 0 {
            format!("{name} {ma}.{mi:02}{}", (b'a' + up as u8) as char)
        } else {
            format!("{name} {ma}.{mi}.{up}")
        }
    }
}

// ---------------------------------------------------------------- server

/// `OP_LOGINREQUEST`.
pub fn login_request(h: &HelloInfo) -> Packet {
    let mut w = Writer::new();
    w.bytes(&h.user_hash.0).u32(0).u16(h.tcp_port);
    let (ma, mi, up) = h.version;
    let mut tags = vec![
        Tag::id(ct::NAME, TagValue::Str(h.nick.clone())),
        Tag::id(ct::VERSION, TagValue::U32(EDONKEY_VERSION)),
        Tag::id(
            ct::SERVER_FLAGS,
            TagValue::U32(
                srvcap::ZLIB
                    | srvcap::NEWTAGS
                    | srvcap::LARGEFILES
                    | srvcap::UNICODE
                    | srvcap::SUPPORTCRYPT
                    | if h.nat_callback {
                        srvcap::NAT_CALLBACK | srvcap::WAKE_KEEPALIVE
                    } else {
                        0
                    },
            ),
        ),
        Tag::id(
            ct::EMULE_VERSION,
            TagValue::U32(OPENMULE_CLIENT_ID << 24 | ma << 17 | mi << 10 | up << 7),
        ),
    ];
    // Also tells the server we read IPv6 sources.
    tags.extend(h.ipv6.map(v6_tag));
    tag::write_list_u32(&mut w, &tags, Form::File).expect("small tags");
    Packet::new(proto::EDONKEY, server::LOGINREQUEST, w.into_inner())
}

/// `OP_IPV6_UPDATE`: the IPv6 the server should test and publish, or none.
pub fn ipv6_update(ip: Option<Ipv6Addr>) -> Packet {
    let bytes = ip.map_or([0; 16], |ip| ip.octets());
    Packet::new(proto::EDONKEY, server::IPV6_UPDATE, bytes.to_vec())
}

/// A file as announced to a server or returned by a search.
#[derive(Debug, Clone, PartialEq)]
pub struct FileEntry {
    pub hash: Md4Hash,
    pub client_id: u32,
    pub port: u16,
    pub tags: Vec<Tag>,
}

impl FileEntry {
    pub fn name(&self) -> Option<&str> {
        tag_str(&self.tags, ft::FILENAME)
    }
    pub fn size(&self) -> Option<u64> {
        tags_file_size(&self.tags)
    }
    pub fn sources(&self) -> u64 {
        tag_u64(&self.tags, ft::SOURCES).unwrap_or(0)
    }
    pub fn complete_sources(&self) -> u64 {
        tag_u64(&self.tags, ft::COMPLETE_SOURCES).unwrap_or(0)
    }
    pub fn tag_str(&self, id: u8) -> Option<&str> {
        tag_str(&self.tags, id)
    }
    pub fn tag_u64(&self, id: u8) -> Option<u64> {
        tag_u64(&self.tags, id)
    }
    fn read(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            hash: Md4Hash(r.array()?),
            client_id: r.u32()?,
            port: r.u16()?,
            tags: tag::read_list_u32(r)?,
        })
    }
}

/// One shared file for `OP_OFFERFILES`.
pub struct Offer<'a> {
    pub hash: Md4Hash,
    pub name: &'a str,
    pub size: u64,
    pub complete: bool,
}

/// `OP_OFFERFILES`. With `compression` (server flag) the client ID/port fields
/// use the special "complete/incomplete" markers, as eMule does.
pub fn offer_files(files: &[Offer<'_>], my_id: u32, my_port: u16, srv_flags: u32) -> Packet {
    let mut w = Writer::new();
    w.u32(files.len() as u32);
    let large_ok = srv_flags & srvflag::LARGEFILES != 0;
    for f in files {
        let (id, port) = if srv_flags & srvflag::COMPRESSION != 0 {
            if f.complete {
                (0xFBFB_FBFB, 0xFBFB)
            } else {
                (0xFCFC_FCFC, 0xFCFC)
            }
        } else {
            (my_id, my_port)
        };
        w.bytes(&f.hash.0).u32(id).u16(port);
        let mut tags = vec![Tag::id(ft::FILENAME, TagValue::Str(f.name.to_owned()))];
        tags.extend(size_tags(f.size, large_ok));
        let ty = file_type(f.name);
        if !ty.is_empty() {
            tags.push(Tag::id(ft::FILETYPE, TagValue::Str(ty.to_owned())));
        }
        let form = if srv_flags & srvflag::NEWTAGS != 0 {
            Form::Wire
        } else {
            Form::File
        };
        tag::write_list_u32(&mut w, &tags, form).expect("bounded tags");
    }
    Packet::new(proto::EDONKEY, server::OFFERFILES, w.into_inner())
}

/// Search filter: what the user typed plus optional constraints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    /// eD2K type: "Audio", "Video", "Image", "Doc", "Pro", "Arc", "Iso".
    pub file_type: Option<String>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub extension: Option<String>,
    pub min_sources: Option<u32>,
}

impl SearchQuery {
    pub fn keywords(&self) -> Vec<String> {
        self.text
            .split(|c: char| c.is_whitespace() || ",;.-_()[]{}!?\"'".contains(c))
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    }

    /// Search expression tree in prefix notation: `n-1` AND operators, then terms.
    pub fn encode_expr(&self, large_ok: bool) -> Vec<u8> {
        let mut terms: Vec<Vec<u8>> = Vec::new();
        for k in self.keywords() {
            let mut w = Writer::new();
            w.u8(1).str16(k.as_bytes()).expect("short keyword");
            terms.push(w.into_inner());
        }
        let str_meta = |v: &str, id: u8| {
            let mut w = Writer::new();
            w.u8(2).str16(v.as_bytes()).expect("short").u16(1).u8(id);
            w.into_inner()
        };
        let num_meta = |v: u64, op: u8, id: u8| {
            let mut w = Writer::new();
            if v > u64::from(u32::MAX) && large_ok {
                w.u8(8).u64(v);
            } else {
                w.u8(3).u32(v.min(u64::from(u32::MAX)) as u32);
            }
            w.u8(op).u16(1).u8(id);
            w.into_inner()
        };
        if let Some(t) = &self.file_type {
            terms.push(str_meta(t, ft::FILETYPE));
        }
        if let Some(e) = &self.extension {
            terms.push(str_meta(e, ft::FILEFORMAT));
        }
        if let Some(v) = self.min_size {
            terms.push(num_meta(v, 1, ft::FILESIZE)); // GREATER
        }
        if let Some(v) = self.max_size {
            terms.push(num_meta(v, 2, ft::FILESIZE)); // LESS
        }
        if let Some(v) = self.min_sources {
            terms.push(num_meta(u64::from(v), 1, ft::SOURCES));
        }
        let mut out = Vec::new();
        for _ in 1..terms.len() {
            out.extend_from_slice(&[0, 0]); // AND
        }
        for t in terms {
            out.extend(t);
        }
        out
    }
}

/// `OP_GETSOURCES` for one file; `obfu` asks for `FOUNDSOURCES_OBFU` (user hashes, crypt flags).
pub fn get_sources(hash: &Md4Hash, size: u64, obfu: bool) -> Packet {
    let mut w = Writer::new();
    w.bytes(&hash.0);
    if size > OLD_MAX_FILE_SIZE {
        w.u32(0).u64(size);
    } else {
        w.u32(size as u32);
    }
    let op = if obfu {
        server::GETSOURCES_OBFU
    } else {
        server::GETSOURCES
    };
    Packet::new(proto::EDONKEY, op, w.into_inner())
}

/// A download source as reported by a server or peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceAddr {
    pub client_id: u32,
    pub port: u16,
    /// Needed to open an obfuscated connection to the source.
    pub user_hash: Option<Md4Hash>,
    /// eMule crypt options: bit 0 supported, bit 1 requested, bit 2 required.
    pub crypt: u8,
    /// A global IPv6 to dial instead (with `client_id` = [`IPV6_SENTINEL`] when that is all).
    pub ipv6: Option<Ipv6Addr>,
    /// The server a LowID is logged in to, as source exchange names it.
    pub server: Option<SocketAddrV4>,
}

impl SourceAddr {
    pub fn new(client_id: u32, port: u16) -> Self {
        Self {
            client_id,
            port,
            user_hash: None,
            crypt: 0,
            ipv6: None,
            server: None,
        }
    }
}

/// Messages a server sends over TCP.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerMsg {
    Message(String),
    IdChange {
        id: u32,
        flags: u32,
        /// The 24-byte form with "your port": the server took our NAT callback opt-in.
        extended: bool,
    },
    Status {
        users: u32,
        files: u32,
    },
    Ident {
        hash: Md4Hash,
        name: Option<String>,
        description: Option<String>,
        /// The verdict on our IPv6 (`st::IPV6_STATUS`).
        ipv6_status: Option<u8>,
        /// The server relays IPv6 callbacks (`st::IPV6_CALLBACK` bit 0).
        ipv6_callback: bool,
        /// Its UDP flags (`st::UDPFLAGS`), as a status answer would give them.
        udp_flags: Option<u32>,
    },
    ServerList(Vec<(Ipv4Addr, u16)>),
    SearchResults {
        results: Vec<FileEntry>,
        more: bool,
    },
    FoundSources {
        hash: Md4Hash,
        sources: Vec<SourceAddr>,
    },
    CallbackRequested {
        ip: Ipv4Addr,
        port: u16,
    },
    Ipv6CallbackRequested {
        ip: Ipv6Addr,
        port: u16,
    },
    /// `<lowid 4><reason 1>` from newer servers; empty from older ones.
    CallbackFailed {
        low_id: Option<u32>,
        reason: u8,
    },
    /// NAT-T: a LowID peer's UDP endpoint to punch (and dial, when we asked for it).
    HolePunchInfo(HolePunch),
    HolePunchFail {
        target: u32,
        reason: u8,
    },
    /// `OP_NAT_CALLBACKREQUESTED`: a LowID's endpoint to dial, or a wake.
    NatCallback(NatForward),
    Reject,
    Unknown(u8),
}

/// A forwarded NAT callback (`0x37` over TCP, `0xA7` over UDP): `<ip 4><udp port 2>
/// <requester id 4>[<crypt 1><user hash 16>]`. Requester ID 0 comes from a client on
/// another server (or asks for no reverse callback).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NatForward {
    pub ip: Ipv4Addr,
    pub udp_port: u16,
    pub requester: u32,
    pub crypt: Option<(u8, Md4Hash)>,
}

impl NatForward {
    pub fn decode(b: &[u8]) -> Option<Self> {
        let mut r = Reader::new(b);
        let ip = Ipv4Addr::from(r.array::<4>().ok()?);
        let udp_port = r.u16().ok()?;
        let requester = r.u32().ok()?;
        let crypt = match (r.u8(), r.array::<16>()) {
            (Ok(c), Ok(h)) => Some((c, Md4Hash(h))),
            _ => None,
        };
        Some(Self {
            ip,
            udp_port,
            requester,
            crypt,
        })
    }
}

/// `OP_NAT_CALLBACKREQUEST` to our own server: `<target 4><us 4>`.
pub fn nat_callback_request(target: u32, us: u32) -> Packet {
    let mut w = Writer::new();
    w.u32(target).u32(us);
    Packet::new(
        proto::EDONKEY,
        server_udp::NAT_CALLBACKREQUEST,
        w.into_inner(),
    )
}

/// `OP_NAT_CALLBACKREQUEST` to the source's own server (ed2k-server 0.9.86):
/// `<target 4><0 4><crypt 1>[<our hash 16>]`.
pub fn foreign_callback_request(target: u32, crypt: u8, us: Option<&Md4Hash>) -> Packet {
    let mut w = Writer::new();
    w.u32(target).u32(0).u8(crypt);
    if let Some(h) = us {
        w.bytes(&h.0);
    }
    Packet::new(
        proto::EDONKEY,
        server_udp::NAT_CALLBACKREQUEST,
        w.into_inner(),
    )
}

/// `OP_LOWID_HOLEPUNCH_INFO`, as ed2k-server sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolePunch {
    pub ip: Ipv4Addr,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub user_hash: Md4Hash,
    /// The server ID of the peer described (29 bytes and longer).
    pub peer_id: Option<u32>,
    /// The peer's crypt options (bit 0: supports obfuscation).
    pub crypt: u8,
    /// Our own UDP endpoint as the server saw it (36 bytes and longer).
    pub own: Option<(Ipv4Addr, u16)>,
}

impl ServerMsg {
    pub fn decode(p: &Packet) -> Result<Self> {
        Self::decode_with(p, false)
    }

    /// `ipv6_sources`: we gave the server an IPv6 on this connection, so a source with the
    /// [`IPV6_SENTINEL`] ID carries 16 more bytes: its IPv6.
    pub fn decode_with(p: &Packet, ipv6_sources: bool) -> Result<Self> {
        let mut r = Reader::new(&p.payload);
        Ok(match p.opcode {
            server::SERVERMESSAGE => ServerMsg::Message(tag::decode_str(r.str16()?)),
            server::IDCHANGE => {
                let id = r.u32()?;
                let flags = if r.remaining() >= 4 { r.u32()? } else { 0 };
                let extended = p.payload.len() >= 24;
                ServerMsg::IdChange {
                    id,
                    flags,
                    extended,
                }
            }
            server::SERVERSTATUS => ServerMsg::Status {
                users: r.u32()?,
                files: r.u32()?,
            },
            server::SERVERIDENT => {
                let hash = Md4Hash(r.array()?);
                r.skip(6)?;
                let tags = tag::read_list_u32(&mut r)?;
                ServerMsg::Ident {
                    hash,
                    name: tag_str(&tags, 0x01).map(str::to_owned),
                    description: tag_str(&tags, 0x0B).map(str::to_owned),
                    ipv6_status: tag_u64(&tags, crate::opcodes::st::IPV6_STATUS)
                        .and_then(|v| u8::try_from(v).ok()),
                    ipv6_callback: tag_u64(&tags, crate::opcodes::st::IPV6_CALLBACK)
                        .is_some_and(|v| v & 1 != 0),
                    udp_flags: tag_u64(&tags, crate::opcodes::st::UDPFLAGS).map(|v| v as u32),
                }
            }
            server::SERVERLIST => {
                let n = r.u8()?;
                let list = (0..n)
                    .map(|_| Ok((Ipv4Addr::from(r.array::<4>()?), r.u16()?)))
                    .collect::<Result<_>>()?;
                ServerMsg::ServerList(list)
            }
            server::SEARCHRESULT => {
                let n = r.u32()?;
                if n as usize > r.remaining() / 26 {
                    return Err(Error::Invalid("result count exceeds data"));
                }
                let results = (0..n)
                    .map(|_| FileEntry::read(&mut r))
                    .collect::<Result<_>>()?;
                ServerMsg::SearchResults {
                    results,
                    more: r.u8().unwrap_or(0) != 0,
                }
            }
            server::FOUNDSOURCES | server::FOUNDSOURCES_OBFU => {
                let hash = Md4Hash(r.array()?);
                let n = r.u8()?;
                let mut sources = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    let mut s = SourceAddr::new(r.u32()?, r.u16()?);
                    if p.opcode == server::FOUNDSOURCES_OBFU {
                        s.crypt = r.u8()?;
                        if s.crypt & 0x80 != 0 {
                            s.user_hash = Some(Md4Hash(r.array()?));
                        }
                        s.crypt &= 0x07;
                    }
                    if ipv6_sources && s.client_id == IPV6_SENTINEL {
                        s.ipv6 = Some(Ipv6Addr::from(r.array::<16>()?)).filter(is_global_v6);
                    }
                    sources.push(s);
                }
                ServerMsg::FoundSources { hash, sources }
            }
            server::CALLBACKREQUESTED => ServerMsg::CallbackRequested {
                ip: Ipv4Addr::from(r.array::<4>()?),
                port: r.u16()?,
            },
            server::IPV6_CALLBACKREQUESTED => ServerMsg::Ipv6CallbackRequested {
                ip: Ipv6Addr::from(r.array::<16>()?),
                port: r.u16()?,
            },
            server::CALLBACK_FAIL => ServerMsg::CallbackFailed {
                low_id: r.u32().ok(),
                reason: r.u8().unwrap_or(0),
            },
            server::LOWID_HOLEPUNCH_INFO => {
                let ip = Ipv4Addr::from(r.array::<4>()?);
                let tcp_port = r.u16()?;
                let udp_port = r.u16()?;
                let user_hash = Md4Hash(r.array()?);
                r.u8()?; // role: opaque
                let peer_id = r.u32().ok();
                let crypt = r.u8().unwrap_or(0);
                let own = (|| Some((Ipv4Addr::from(r.array::<4>().ok()?), r.u16().ok()?)))()
                    .filter(|(ip, port)| !ip.is_unspecified() && *port != 0);
                ServerMsg::HolePunchInfo(HolePunch {
                    ip,
                    tcp_port,
                    udp_port,
                    user_hash,
                    peer_id,
                    crypt,
                    own,
                })
            }
            server::LOWID_HOLEPUNCH_FAIL => ServerMsg::HolePunchFail {
                target: r.u32()?,
                reason: r.u8()?,
            },
            server::NAT_CALLBACKREQUESTED => match NatForward::decode(&p.payload) {
                Some(f) => ServerMsg::NatCallback(f),
                None => ServerMsg::Unknown(server::NAT_CALLBACKREQUESTED),
            },
            server::REJECT => ServerMsg::Reject,
            op => ServerMsg::Unknown(op),
        })
    }
}

/// `OP_SEARCHREQUEST`.
pub fn search_request(q: &SearchQuery, large_ok: bool) -> Packet {
    Packet::new(
        proto::EDONKEY,
        server::SEARCHREQUEST,
        q.encode_expr(large_ok),
    )
}

// ---------------------------------------------------------------- server UDP

/// `OP_GLOBSERVSTATREQ`: ping a server's UDP port (TCP port + 4).
/// The obfuscated status ping, raw to the server's TCP port + 12: `<challenge 4>` and up to
/// 15 random bytes. The answer comes server-way, keyed with the challenge.
pub fn crypt_ping(challenge: u32, padding: &[u8]) -> Vec<u8> {
    let mut b = challenge.to_le_bytes().to_vec();
    b.extend_from_slice(&padding[..padding.len().min(15)]);
    b
}

pub fn server_status_request(challenge: u32) -> Packet {
    Packet::new(
        proto::EDONKEY,
        server_udp::GLOBSERVSTATREQ,
        challenge.to_le_bytes().to_vec(),
    )
}

/// `OP_GLOBSERVSTATRES`; later fields are only sent by newer servers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServerStatus {
    pub challenge: u32,
    pub users: u32,
    pub files: u32,
    pub max_users: u32,
    pub udp_flags: u32,
    pub low_id_users: u32,
    pub udp_obfuscation_port: u16,
    pub tcp_obfuscation_port: u16,
    pub udp_key: u32,
}

impl ServerStatus {
    pub fn decode(payload: &[u8]) -> Result<Self> {
        let mut r = Reader::new(payload);
        let mut st = ServerStatus {
            challenge: r.u32()?,
            users: r.u32()?,
            files: r.u32()?,
            ..Default::default()
        };
        st.max_users = r.u32().unwrap_or(0);
        let _soft_hard_files = (r.u32().unwrap_or(0), r.u32().unwrap_or(0));
        st.udp_flags = r.u32().unwrap_or(0);
        st.low_id_users = r.u32().unwrap_or(0);
        st.udp_obfuscation_port = r.u16().unwrap_or(0);
        st.tcp_obfuscation_port = r.u16().unwrap_or(0);
        st.udp_key = r.u32().unwrap_or(0);
        Ok(st)
    }
}

/// `OP_GLOBSEARCHREQ`/`REQ2` for another server's UDP port.
pub fn global_search_request(q: &SearchQuery, udp_flags: u32) -> Packet {
    let op = if udp_flags & udpflag::EXT_GETFILES != 0 {
        server_udp::GLOBSEARCHREQ2
    } else {
        server_udp::GLOBSEARCHREQ
    };
    let large = udp_flags & udpflag::LARGEFILES != 0;
    Packet::new(proto::EDONKEY, op, q.encode_expr(large))
}

/// Splits datagrams that pack several answers, each after the first prefixed by
/// the protocol byte and `opcode` again (as servers send them).
fn each_record<T>(
    payload: &[u8],
    opcode: u8,
    mut read: impl FnMut(&mut Reader<'_>) -> Result<T>,
) -> Result<Vec<T>> {
    let mut r = Reader::new(payload);
    let mut out = Vec::new();
    loop {
        out.push(read(&mut r)?);
        if !r.rest().starts_with(&[proto::EDONKEY, opcode]) {
            return Ok(out);
        }
        r.skip(2)?;
    }
}

/// `OP_GLOBSEARCHRES`: one or more results.
pub fn decode_global_results(payload: &[u8]) -> Result<Vec<FileEntry>> {
    each_record(payload, server_udp::GLOBSEARCHRES, FileEntry::read)
}

/// `OP_GLOBGETSOURCES2` (hash + size, 64-bit sizes as 0 + u64) or the old
/// hash-only `OP_GLOBGETSOURCES`.
pub fn global_sources_request(files: &[(Md4Hash, u64)], udp_flags: u32) -> Packet {
    let mut w = Writer::new();
    let v2 = udp_flags & udpflag::EXT_GETSOURCES2 != 0;
    for (hash, size) in files {
        w.bytes(&hash.0);
        if v2 {
            match u32::try_from(*size) {
                Ok(s) => w.u32(s),
                Err(_) => w.u32(0).u64(*size),
            };
        }
    }
    let op = if v2 {
        server_udp::GLOBGETSOURCES2
    } else {
        server_udp::GLOBGETSOURCES
    };
    Packet::new(proto::EDONKEY, op, w.into_inner())
}

/// `OP_GLOBFOUNDSOURCES`: per file, its hash and up to 255 (ID, port) sources.
pub fn decode_global_sources(payload: &[u8]) -> Result<Vec<(Md4Hash, Vec<SourceAddr>)>> {
    each_record(payload, server_udp::GLOBFOUNDSOURCES, |r| {
        let hash = Md4Hash(r.array()?);
        let n = r.u8()?;
        let sources = (0..n)
            .map(|_| Ok(SourceAddr::new(r.u32()?, r.u16()?)))
            .collect::<Result<_>>()?;
        Ok((hash, sources))
    })
}

/// `OP_CALLBACKREQUEST` asking the server to make a LowID client connect to us.
pub fn callback_request(low_id: u32) -> Packet {
    Packet::new(
        proto::EDONKEY,
        server::CALLBACKREQUEST,
        low_id.to_le_bytes().to_vec(),
    )
}

/// `OP_IPV6_CALLBACK_REQUEST`: the LowID source should dial our IPv6.
pub fn ipv6_callback_request(low_id: u32) -> Packet {
    Packet::new(
        proto::EDONKEY,
        server::IPV6_CALLBACK_REQUEST,
        low_id.to_le_bytes().to_vec(),
    )
}

/// `OP_LOWID_HOLEPUNCH_REQUEST`: ask the server to have LowID `target` and us punch.
pub fn holepunch_request(target: u32, udp_port: u16) -> Packet {
    let mut w = Writer::new();
    w.u32(target).u16(udp_port);
    Packet::new(
        proto::EDONKEY,
        server::LOWID_HOLEPUNCH_REQUEST,
        w.into_inner(),
    )
}

/// `OP_NATT_KEEPALIVE` (server UDP): our user hash, sent from the client UDP socket.
pub fn natt_keepalive(user_hash: &Md4Hash) -> Packet {
    Packet::new(
        proto::EDONKEY,
        server_udp::NATT_KEEPALIVE,
        user_hash.0.to_vec(),
    )
}

// ---------------------------------------------------------------- client <-> client

/// Number of part slots in `OP_FILESTATUS` (`size / PARTSIZE + 1`).
pub fn ed2k_part_count(size: u64) -> u16 {
    (size / PARTSIZE + 1) as u16
}

/// Part availability bitmap; `None` = complete source.
pub fn encode_part_status(parts: Option<&[bool]>) -> Vec<u8> {
    let mut w = Writer::new();
    match parts {
        None => {
            w.u16(0);
        }
        Some(p) => {
            w.u16(p.len() as u16);
            for chunk in p.chunks(8) {
                w.u8(chunk
                    .iter()
                    .enumerate()
                    .fold(0, |b, (i, &on)| b | u8::from(on) << i));
            }
        }
    }
    w.into_inner()
}

pub fn decode_part_status(r: &mut Reader<'_>) -> Result<Option<Vec<bool>>> {
    let n = r.u16()? as usize;
    if n == 0 {
        return Ok(None);
    }
    let bytes = r.bytes(n.div_ceil(8))?;
    Ok(Some(
        (0..n).map(|i| bytes[i / 8] >> (i % 8) & 1 == 1).collect(),
    ))
}

/// Builds a client packet carrying just a file hash (+ optional extra bytes).
/// `OP_MESSAGE`: a chat message.
pub fn message(text: &str) -> Packet {
    let mut w = Writer::new();
    w.str16(text.as_bytes()).expect("short text");
    Packet::new(proto::EDONKEY, client::MESSAGE, w.into_inner())
}

/// `OP_ASKSHAREDDIRSANS`: the names of our shared folders.
pub fn shared_dirs(dirs: &[String]) -> Packet {
    let mut w = Writer::new();
    w.u32(dirs.len() as u32);
    for d in dirs {
        w.str16(d.as_bytes()).expect("folder names are short");
    }
    Packet::new(proto::EDONKEY, client::ASKSHAREDDIRSANS, w.into_inner())
}

/// Folder names as the peer wrote them: it wants them back unchanged.
pub fn decode_shared_dirs(payload: &[u8]) -> Result<Vec<Vec<u8>>> {
    let mut r = Reader::new(payload);
    let n = r.u32()?;
    if n as usize > r.remaining() / 2 {
        return Err(Error::Invalid("folder count exceeds data"));
    }
    (0..n).map(|_| Ok(r.str16()?.to_vec())).collect()
}

/// `OP_ASKSHAREDFILESDIR`: asks for the files of one shared folder.
pub fn ask_shared_dir(dir: &[u8]) -> Packet {
    let mut w = Writer::new();
    w.str16(dir).expect("it came with a 16-bit length");
    Packet::new(proto::EDONKEY, client::ASKSHAREDFILESDIR, w.into_inner())
}

/// Our shared files for another client: all, or those of the folder it asked for. As many
/// as fit in a packet. `id` and `port` are ours, 0 with a Low ID.
pub fn shared_files(dir: Option<&[u8]>, files: &[Offer<'_>], id: u32, port: u16) -> Packet {
    let mut list = Writer::new();
    let mut n = 0u32;
    let mut size = 0;
    for f in files {
        let mut w = Writer::new();
        w.bytes(&f.hash.0).u32(id).u16(port);
        let mut tags = vec![Tag::id(ft::FILENAME, TagValue::Str(f.name.to_owned()))];
        tags.extend(size_tags(f.size, true));
        let ty = file_type(f.name);
        if !ty.is_empty() {
            tags.push(Tag::id(ft::FILETYPE, TagValue::Str(ty.to_owned())));
        }
        tag::write_list_u32(&mut w, &tags, Form::File).expect("bounded tags");
        let w = w.into_inner();
        size += w.len();
        if size > crate::packet::MAX_PACKET_SIZE - 70_000 {
            break;
        }
        list.bytes(&w);
        n += 1;
    }
    let mut w = Writer::new();
    if let Some(d) = dir {
        w.str16(d).expect("it came with a 16-bit length");
    }
    w.u32(n).bytes(&list.into_inner());
    let op = match dir {
        Some(_) => client::ASKSHAREDFILESDIRANS,
        None => client::ASKSHAREDFILESANSWER,
    };
    Packet::new(proto::EDONKEY, op, w.into_inner())
}

/// The files in either answer of [`shared_files`].
pub fn decode_shared_files(p: &Packet) -> Result<Vec<FileEntry>> {
    let mut r = Reader::new(&p.payload);
    if p.opcode == client::ASKSHAREDFILESDIRANS {
        r.str16()?;
    }
    let n = r.u32()?;
    if n as usize > r.remaining() / 26 {
        return Err(Error::Invalid("file count exceeds data"));
    }
    (0..n).map(|_| FileEntry::read(&mut r)).collect()
}

/// The picture (BMP) in an `OP_CHATCAPTCHAREQ`; checked as little as needed to show it.
pub fn decode_captcha(payload: &[u8]) -> Result<&[u8]> {
    let mut r = Reader::new(payload);
    for _ in 0..r.u8()? {
        Tag::read_ed2k(&mut r)?;
    }
    let image = r.rest();
    // eMule's own bounds.
    if !(129..4096).contains(&image.len()) || !image.starts_with(b"BM") {
        return Err(Error::Invalid("not a captcha"));
    }
    Ok(image)
}

pub fn hash_packet(proto: u8, op: u8, hash: &Md4Hash, extra: &[u8]) -> Packet {
    Packet::new(proto, op, [&hash.0[..], extra].concat())
}

/// Block request: three half-open ranges (`end` exclusive, unused = 0..0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestParts {
    pub hash: Md4Hash,
    pub ranges: [(u64, u64); 3],
}

impl RequestParts {
    pub fn packet(&self) -> Packet {
        let large = self.ranges.iter().any(|r| r.1 > u64::from(u32::MAX));
        let mut w = Writer::new();
        w.bytes(&self.hash.0);
        for pass in [0, 1] {
            for r in self.ranges {
                let v = if pass == 0 { r.0 } else { r.1 };
                if large {
                    w.u64(v)
                } else {
                    w.u32(v as u32)
                };
            }
        }
        if large {
            Packet::new(proto::EMULE, emule::REQUESTPARTS_I64, w.into_inner())
        } else {
            Packet::new(proto::EDONKEY, client::REQUESTPARTS, w.into_inner())
        }
    }

    pub fn decode(p: &Packet) -> Result<Self> {
        let large = p.opcode == emule::REQUESTPARTS_I64 && p.proto == proto::EMULE;
        let mut r = Reader::new(&p.payload);
        let hash = Md4Hash(r.array()?);
        let mut v = [0u64; 6];
        for x in &mut v {
            *x = if large { r.u64()? } else { r.u32()?.into() };
        }
        Ok(Self {
            hash,
            ranges: [(v[0], v[3]), (v[1], v[4]), (v[2], v[5])],
        })
    }
}

/// `OP_SENDINGPART(_I64)`: a data block, `start..end`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendingPart {
    pub hash: Md4Hash,
    pub start: u64,
    pub data: Vec<u8>,
}

impl SendingPart {
    pub fn packet(&self) -> Packet {
        let end = self.start + self.data.len() as u64;
        let mut w = Writer::new();
        w.bytes(&self.hash.0);
        if end > u64::from(u32::MAX) {
            w.u64(self.start).u64(end).bytes(&self.data);
            Packet::new(proto::EMULE, emule::SENDINGPART_I64, w.into_inner())
        } else {
            w.u32(self.start as u32).u32(end as u32).bytes(&self.data);
            Packet::new(proto::EDONKEY, client::SENDINGPART, w.into_inner())
        }
    }

    pub fn decode(p: &Packet) -> Result<Self> {
        let large = p.opcode == emule::SENDINGPART_I64 && p.proto == proto::EMULE;
        let mut r = Reader::new(&p.payload);
        let hash = Md4Hash(r.array()?);
        let (start, end) = if large {
            (r.u64()?, r.u64()?)
        } else {
            (r.u32()?.into(), r.u32()?.into())
        };
        let data = r.rest();
        if end < start || end - start != data.len() as u64 {
            return Err(Error::Invalid("block length mismatch"));
        }
        Ok(Self {
            hash,
            start,
            data: data.to_vec(),
        })
    }
}

/// `OP_HASHSETANSWER`: file hash + part hashes.
pub fn hashset_answer(hash: &Md4Hash, parts: &[Md4Hash]) -> Packet {
    let mut w = Writer::new();
    w.bytes(&hash.0).u16(parts.len() as u16);
    for p in parts {
        w.bytes(&p.0);
    }
    Packet::new(proto::EDONKEY, client::HASHSETANSWER, w.into_inner())
}

pub fn decode_hashset_answer(payload: &[u8]) -> Result<(Md4Hash, Vec<Md4Hash>)> {
    let mut r = Reader::new(payload);
    let hash = Md4Hash(r.array()?);
    let n = r.u16()? as usize;
    if n * 16 > r.remaining() {
        return Err(Error::Invalid("hash set larger than packet"));
    }
    Ok((
        hash,
        (0..n)
            .map(|_| r.array().map(Md4Hash))
            .collect::<Result<_>>()?,
    ))
}

/// `OP_QUEUERANKING` (eMule): u16 rank + 10 zero bytes.
pub fn queue_ranking(rank: u16) -> Packet {
    let mut w = Writer::new();
    w.u16(rank).bytes(&[0; 10]);
    Packet::new(proto::EMULE, emule::QUEUERANKING, w.into_inner())
}

/// `OP_REQFILENAMEANSWER`.
pub fn filename_answer(hash: &Md4Hash, name: &str) -> Packet {
    let mut w = Writer::new();
    w.bytes(&hash.0)
        .str16(name.as_bytes())
        .expect("file names are short");
    Packet::new(proto::EDONKEY, client::REQFILENAMEANSWER, w.into_inner())
}

/// `OP_ANSWERSOURCES2` entries (SX2 version 4): ID, port, server IP/port, user hash, crypt.
/// `OP_ANSWERSOURCES2` version 4; a LowID carries its server (zero for a HighID).
pub fn answer_sources2(
    hash: &Md4Hash,
    sources: &[(u32, u16, Md4Hash, Option<SocketAddrV4>)],
) -> Packet {
    let mut w = Writer::new();
    w.u8(4).bytes(&hash.0).u16(sources.len() as u16);
    for (id, port, user, server) in sources {
        let (sip, sport) = server.map_or((0, 0), |a| (ip_to_id(*a.ip()), a.port()));
        w.u32(*id)
            .u16(*port)
            .u32(sip)
            .u16(sport)
            .bytes(&user.0)
            .u8(0);
    }
    Packet::new(proto::EMULE, emule::ANSWERSOURCES2, w.into_inner())
}

/// Decodes `OP_ANSWERSOURCES2` (versions 1..=4) into (client id, port).
pub fn decode_answer_sources2(payload: &[u8]) -> Result<(Md4Hash, Vec<SourceAddr>)> {
    let mut r = Reader::new(payload);
    let ver = r.u8()?;
    let hash = Md4Hash(r.array()?);
    let n = r.u16()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let mut s = SourceAddr::new(r.u32()?, r.u16()?);
        let server = SocketAddrV4::new(id_to_ip(r.u32()?), r.u16()?);
        if is_low_id(s.client_id) && !server.ip().is_unspecified() && server.port() != 0 {
            s.server = Some(server);
        }
        if ver >= 2 {
            s.user_hash = Some(Md4Hash(r.array()?));
        }
        if ver >= 4 {
            s.crypt = r.u8()? & 0x07;
        }
        out.push(s);
    }
    Ok((hash, out))
}

/// `OP_REQUESTSOURCES2`: SX2 version 4, no options, file hash.
pub fn request_sources2(hash: &Md4Hash) -> Packet {
    let mut w = Writer::new();
    w.u8(4).u16(0).bytes(&hash.0);
    Packet::new(proto::EMULE, emule::REQUESTSOURCES2, w.into_inner())
}

#[cfg(test)]
mod tests {
    #[test]
    fn server_udp_answers() {
        // Two files packed in one OP_GLOBFOUNDSOURCES datagram.
        let (a, b) = (Md4Hash([1; 16]), Md4Hash([2; 16]));
        let mut d = a.0.to_vec();
        d.extend_from_slice(&[1, 4, 3, 2, 1, 0x36, 0x12]);
        d.extend_from_slice(&[proto::EDONKEY, server_udp::GLOBFOUNDSOURCES]);
        d.extend_from_slice(&b.0);
        d.push(0);
        let got = decode_global_sources(&d).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].0, got[0].1[0].port, got[1].1.len()), (a, 0x1236, 0));
        // Old servers stop after users/files; new ones add flags and obfuscation ports.
        let mut st = 0x55AA_1234u32.to_le_bytes().to_vec();
        st.extend_from_slice(&[10, 0, 0, 0, 20, 0, 0, 0]);
        assert_eq!(ServerStatus::decode(&st).unwrap().files, 20);
        st.extend_from_slice(&[0; 12]);
        st.extend_from_slice(&udpflag::TCPOBFUSCATION.to_le_bytes());
        st.extend_from_slice(&[0, 0, 0, 0, 0x10, 0x27, 0x11, 0x27, 9, 0, 0, 0]);
        let full = ServerStatus::decode(&st).unwrap();
        assert_eq!((full.tcp_obfuscation_port, full.udp_key), (0x2711, 9));
        let req = global_sources_request(&[(a, 5), (b, 1 << 33)], udpflag::EXT_GETSOURCES2);
        assert_eq!(req.payload.len(), 20 + 28);
    }

    use super::*;

    fn me() -> HelloInfo {
        HelloInfo {
            user_hash: Md4Hash::digest(b"me"),
            client_id: ip_to_id(Ipv4Addr::new(1, 2, 3, 4)),
            tcp_port: 4662,
            udp_port: 4672,
            kad_udp_port: 4672,
            nick: "openmule user".into(),
            server: (Ipv4Addr::new(5, 6, 7, 8), 4661),
            version: (0, 1, 0),
            secure_ident: true,
            crypt_required: false,
            ipv6: Some("2a01:4f8::1".parse().unwrap()),
            natt: false,
            nat_callback: false,
            hide_shares: true,
        }
    }

    #[test]
    fn hello_roundtrip() {
        for answer in [false, true] {
            let p = me().packet(answer);
            let h = PeerHello::decode(&p.payload, answer).unwrap();
            assert_eq!(h.user_hash, me().user_hash);
            assert_eq!(id_to_ip(h.client_id), Ipv4Addr::new(1, 2, 3, 4));
            assert_eq!((h.tcp_port, h.udp_port, h.kad_udp_port), (4662, 4672, 4672));
            assert_eq!(h.nick, "openmule user");
            assert!(h.supports_large_files() && h.supports_sx2());
            assert_eq!(h.software(), "openmule 0.1.0");
            assert_eq!(h.server, Some((Ipv4Addr::new(5, 6, 7, 8), 4661)));
            assert_eq!(h.ipv6, me().ipv6);
        }
        // Only global addresses count: a link-local one is ignored.
        let local = HelloInfo {
            ipv6: Some("fe80::1".parse().unwrap()),
            ..me()
        };
        let h = PeerHello::decode(&local.packet(true).payload, true).unwrap();
        assert_eq!(h.ipv6, None);
        assert!(!is_global_v6(&"2001:db8::1".parse().unwrap()));
    }

    #[test]
    fn low_high_id() {
        assert!(is_low_id(12345));
        assert!(!is_low_id(ip_to_id(Ipv4Addr::new(80, 1, 1, 1))));
    }

    #[test]
    fn search_expression_layout() {
        let q = SearchQuery {
            text: "Big Buck".into(),
            min_size: Some(10),
            ..Default::default()
        };
        let e = q.encode_expr(false);
        // AND AND "big" "buck" size>10
        assert_eq!(&e[..4], [0, 0, 0, 0]);
        assert_eq!(&e[4..10], [1, 3, 0, b'b', b'i', b'g']);
        assert_eq!(&e[e.len() - 9..], [3, 10, 0, 0, 0, 1, 1, 0, ft::FILESIZE]);
        let single = SearchQuery {
            text: "x".into(),
            ..Default::default()
        }
        .encode_expr(false);
        assert_eq!(single, [1, 1, 0, b'x']);
    }

    #[test]
    fn found_sources_and_search_results() {
        let mut w = Writer::new();
        w.bytes(&[7; 16])
            .u8(2)
            .u32(0x0403_0201)
            .u16(4662)
            .u32(99)
            .u16(1);
        let p = Packet::new(proto::EDONKEY, server::FOUNDSOURCES, w.into_inner());
        let ServerMsg::FoundSources { sources, .. } = ServerMsg::decode(&p).unwrap() else {
            panic!()
        };
        assert_eq!(id_to_ip(sources[0].client_id), Ipv4Addr::new(1, 2, 3, 4));
        assert!(is_low_id(sources[1].client_id));

        let mut w = Writer::new();
        w.bytes(&[7; 16]).u8(2);
        w.u32(0x0403_0201).u16(4662).u8(0x83).bytes(&[9; 16]);
        w.u32(0x0403_0202).u16(4662).u8(0x01);
        let p = Packet::new(proto::EDONKEY, server::FOUNDSOURCES_OBFU, w.into_inner());
        let ServerMsg::FoundSources { sources, .. } = ServerMsg::decode(&p).unwrap() else {
            panic!()
        };
        assert_eq!(sources[0].user_hash, Some(Md4Hash([9; 16])));
        assert_eq!((sources[0].crypt, sources[1].crypt), (0x03, 0x01));
        assert_eq!(sources[1].user_hash, None);

        // The IPv6 sentinel: its address follows the obfuscation fields, and is read only
        // when we gave the server an IPv6.
        let v6: Ipv6Addr = "2a01:4f8::7".parse().unwrap();
        let mut w = Writer::new();
        w.bytes(&[7; 16]).u8(2);
        w.u32(IPV6_SENTINEL)
            .u16(4662)
            .u8(0x83)
            .bytes(&[9; 16])
            .bytes(&v6.octets());
        w.u32(0x0403_0202).u16(4662).u8(0x01);
        let p = Packet::new(proto::EDONKEY, server::FOUNDSOURCES_OBFU, w.into_inner());
        let ServerMsg::FoundSources { sources, .. } = ServerMsg::decode_with(&p, true).unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (sources[0].ipv6, sources[0].user_hash),
            (Some(v6), Some(Md4Hash([9; 16])))
        );
        assert_eq!((sources[1].client_id, sources[1].ipv6), (0x0403_0202, None));

        let entry = FileEntry {
            hash: Md4Hash::digest(b"f"),
            client_id: 0,
            port: 0,
            tags: vec![
                Tag::id(ft::FILENAME, TagValue::Str("a.mkv".into())),
                Tag::id(ft::FILESIZE, TagValue::U32(1000)),
                Tag::id(ft::SOURCES, TagValue::U8(5)),
            ],
        };
        let mut w = Writer::new();
        w.u32(1).bytes(&entry.hash.0).u32(0).u16(0);
        tag::write_list_u32(&mut w, &entry.tags, Form::Wire).unwrap();
        w.u8(1);
        let p = Packet::new(proto::EDONKEY, server::SEARCHRESULT, w.into_inner());
        let ServerMsg::SearchResults { results, more } = ServerMsg::decode(&p).unwrap() else {
            panic!()
        };
        assert!(more);
        assert_eq!(
            (results[0].name(), results[0].size(), results[0].sources()),
            (Some("a.mkv"), Some(1000), 5)
        );
    }

    #[test]
    fn block_messages_roundtrip() {
        let h = Md4Hash::digest(b"x");
        for base in [0u64, 5 << 30] {
            let rq = RequestParts {
                hash: h,
                ranges: [(base, base + 10), (base + 10, base + 20), (0, 0)],
            };
            assert_eq!(RequestParts::decode(&rq.packet()).unwrap(), rq);
            let sp = SendingPart {
                hash: h,
                start: base,
                data: vec![1, 2, 3],
            };
            assert_eq!(SendingPart::decode(&sp.packet()).unwrap(), sp);
        }
        let bad = Packet::new(
            proto::EDONKEY,
            client::SENDINGPART,
            [&h.0[..], &[0, 0, 0, 0, 9, 0, 0, 0, 1]].concat(),
        );
        assert!(SendingPart::decode(&bad).is_err());
    }

    #[test]
    fn shared_file_lists() {
        let offer = |n: u8, name, size| Offer {
            hash: Md4Hash([n; 16]),
            name,
            size,
            complete: true,
        };
        let files = [offer(1, "a.avi", 700), offer(2, "ñ.iso", 5 << 32)];
        for dir in [None, Some(&b"Films"[..])] {
            let p = shared_files(dir, &files, 0, 0);
            let back = decode_shared_files(&p).unwrap();
            let seen: Vec<_> = back.iter().map(|f| (f.name(), f.size())).collect();
            assert_eq!(
                seen,
                [(Some("a.avi"), Some(700)), (Some("ñ.iso"), Some(5 << 32))]
            );
            for cut in 0..p.payload.len() {
                let cut = Packet::new(p.proto, p.opcode, p.payload[..cut].to_vec());
                assert!(decode_shared_files(&cut).is_err());
            }
        }
        // A big library is cut to what a packet holds.
        let many: Vec<_> = (0..60_000).map(|_| offer(3, "a name.mkv", 1)).collect();
        let p = shared_files(None, &many, 0, 0);
        assert!(p.payload.len() < crate::packet::MAX_PACKET_SIZE);
        assert!(decode_shared_files(&p).unwrap().len() > 20_000);
        let dirs = decode_shared_dirs(&shared_dirs(&["Films".into(), "Música".into()]).payload);
        assert_eq!(dirs.unwrap()[1], "Música".as_bytes());
        assert!(decode_shared_dirs(&[255; 4]).is_err());
        let image = [&[0][..], b"BM", &[0; 200]].concat();
        assert_eq!(decode_captcha(&image).unwrap().len(), 202);
        assert!(decode_captcha(b"\0<svg>").is_err());
    }

    #[test]
    fn part_status_bits() {
        let parts = [true, false, true, true, false, false, false, false, true];
        let enc = encode_part_status(Some(&parts));
        assert_eq!(enc, [9, 0, 0b0000_1101, 0b1]);
        assert_eq!(
            decode_part_status(&mut Reader::new(&enc)).unwrap().unwrap(),
            parts
        );
        assert_eq!(
            decode_part_status(&mut Reader::new(&encode_part_status(None))).unwrap(),
            None
        );
        assert_eq!(ed2k_part_count(PARTSIZE), 2);
        assert_eq!(ed2k_part_count(1), 1);
    }

    #[test]
    fn holepunch_messages() {
        let mut b = vec![1, 2, 3, 4, 0x36, 0x12, 0x40, 0x1F];
        b.extend_from_slice(&[7; 16]);
        b.push(1); // role
        let short = b.clone();
        b.extend_from_slice(&[9, 0, 0, 0, 3, 5, 6, 7, 8, 0x10, 0x27]);
        let info = |b: Vec<u8>| {
            ServerMsg::decode(&Packet::new(
                proto::EDONKEY,
                server::LOWID_HOLEPUNCH_INFO,
                b,
            ))
            .unwrap()
        };
        let ServerMsg::HolePunchInfo(h) = info(b) else {
            panic!()
        };
        assert_eq!(h.ip, Ipv4Addr::new(1, 2, 3, 4));
        assert_eq!((h.tcp_port, h.udp_port), (0x1236, 0x1F40));
        assert_eq!(h.user_hash, Md4Hash([7; 16]));
        assert_eq!((h.peer_id, h.crypt), (Some(9), 3));
        assert_eq!(h.own, Some((Ipv4Addr::new(5, 6, 7, 8), 10000)));
        let ServerMsg::HolePunchInfo(h) = info(short) else {
            panic!()
        };
        assert_eq!((h.peer_id, h.crypt, h.own), (None, 0, None));
        assert_eq!(holepunch_request(9, 4672).payload, [9, 0, 0, 0, 0x40, 0x12]);
    }

    #[test]
    fn ipv6_callback_messages() {
        let mut b = vec![0x20; 16];
        b.extend_from_slice(&[0x2a, 0, 0, 0, 0x36, 0x12]);
        let p = Packet::new(proto::EDONKEY, server::IPV6_CALLBACKREQUESTED, b);
        assert_eq!(
            ServerMsg::decode(&p).unwrap(),
            ServerMsg::Ipv6CallbackRequested {
                ip: Ipv6Addr::from([0x20; 16]),
                port: 0x2a
            }
        );
        let fail =
            |b: Vec<u8>| ServerMsg::decode(&Packet::new(proto::EDONKEY, server::CALLBACK_FAIL, b));
        assert_eq!(
            fail(vec![7, 0, 0, 0, 6]).unwrap(),
            ServerMsg::CallbackFailed {
                low_id: Some(7),
                reason: 6
            }
        );
        assert_eq!(
            fail(vec![]).unwrap(),
            ServerMsg::CallbackFailed {
                low_id: None,
                reason: 0
            }
        );
    }

    #[test]
    fn ident_carries_the_udp_flags() {
        use crate::tag::{Form, Tag, TagValue};
        let mut w = Writer::new();
        w.bytes(&[7; 16]).bytes(&[0; 6]).u32(1);
        Tag::id(crate::opcodes::st::UDPFLAGS, TagValue::U32(0x10_0000))
            .write(&mut w, Form::Wire)
            .unwrap();
        let p = Packet::new(proto::EDONKEY, server::SERVERIDENT, w.into_inner());
        let Ok(ServerMsg::Ident { udp_flags, .. }) = ServerMsg::decode(&p) else {
            panic!()
        };
        assert_eq!(udp_flags, Some(0x10_0000));
    }

    #[test]
    fn nat_callback_messages() {
        let h = Md4Hash::digest(b"h");
        let mut b = vec![1, 2, 3, 4, 0x60, 0x12, 7, 0, 0, 0];
        let f = NatForward::decode(&b).unwrap();
        assert_eq!(
            (f.ip, f.udp_port, f.requester, f.crypt),
            ([1, 2, 3, 4].into(), 0x1260, 7, None)
        );
        b.push(3);
        b.extend_from_slice(&h.0);
        assert_eq!(NatForward::decode(&b).unwrap().crypt, Some((3, h)));
        assert!(NatForward::decode(&b[..9]).is_none());
        let p = nat_callback_request(9, 11);
        assert_eq!(
            (p.opcode, p.payload.as_slice()),
            (0xA6, &[9, 0, 0, 0, 11, 0, 0, 0][..])
        );
        assert_eq!(foreign_callback_request(9, 1, Some(&h)).payload.len(), 25);
        // Only the 24-byte IDCHANGE takes the opt-in.
        let short = Packet::new(
            proto::EDONKEY,
            server::IDCHANGE,
            [5, 0, 0, 0, 0, 0x10, 0, 0].to_vec(),
        );
        let long = Packet::new(proto::EDONKEY, server::IDCHANGE, [0; 24].to_vec());
        assert!(matches!(
            ServerMsg::decode(&short),
            Ok(ServerMsg::IdChange {
                flags: 0x1000,
                extended: false,
                ..
            })
        ));
        assert!(matches!(
            ServerMsg::decode(&long),
            Ok(ServerMsg::IdChange { extended: true, .. })
        ));
    }

    #[test]
    fn sx2_roundtrip() {
        let h = Md4Hash::digest(b"s");
        let srv = SocketAddrV4::new(Ipv4Addr::new(9, 8, 7, 6), 4661);
        let u = Md4Hash::digest(b"u");
        let p = answer_sources2(
            &h,
            &[(0x0403_0201, 4662, u, None), (77, 4663, u, Some(srv))],
        );
        let (hh, s) = decode_answer_sources2(&p.payload).unwrap();
        assert_eq!((hh, s[0].port, s[0].server), (h, 4662, None));
        assert_eq!((s[1].client_id, s[1].server), (77, Some(srv)));
    }
}
