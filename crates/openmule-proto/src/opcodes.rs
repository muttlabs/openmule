//! Protocol bytes and opcodes (subset in active use; see docs/protocol/ed2k.md).
#![allow(missing_docs)]

/// First byte of every TCP/UDP packet: which protocol the opcode belongs to.
pub mod proto {
    pub const EDONKEY: u8 = 0xE3;
    pub const EMULE: u8 = 0xC5;
    /// zlib-compressed eMule extended packet; decompresses to [`EMULE`].
    pub const PACKED: u8 = 0xD4;
    pub const KADEMLIA: u8 = 0xE4;
    /// zlib-compressed Kad packet; decompresses to [`KADEMLIA`].
    pub const KADEMLIA_PACKED: u8 = 0xE5;
}

/// Client <-> server (TCP, protocol 0xE3).
pub mod server {
    pub const LOGINREQUEST: u8 = 0x01;
    pub const REJECT: u8 = 0x05;
    pub const GETSERVERLIST: u8 = 0x14;
    pub const OFFERFILES: u8 = 0x15;
    pub const SEARCHREQUEST: u8 = 0x16;
    pub const DISCONNECT: u8 = 0x18;
    pub const GETSOURCES: u8 = 0x19;
    pub const CALLBACKREQUEST: u8 = 0x1C;
    pub const QUERY_MORE_RESULT: u8 = 0x21;
    pub const GETSOURCES_OBFU: u8 = 0x23;
    pub const SERVERLIST: u8 = 0x32;
    pub const SEARCHRESULT: u8 = 0x33;
    pub const SERVERSTATUS: u8 = 0x34;
    pub const CALLBACKREQUESTED: u8 = 0x35;
    pub const CALLBACK_FAIL: u8 = 0x36;
    pub const SERVERMESSAGE: u8 = 0x38;
    pub const IDCHANGE: u8 = 0x40;
    pub const SERVERIDENT: u8 = 0x41;
    pub const FOUNDSOURCES: u8 = 0x42;
    pub const FOUNDSOURCES_OBFU: u8 = 0x44;
    /// Our IPv6 address for the server to test and publish (16 bytes, zeros = none).
    pub const IPV6_UPDATE: u8 = 0x63;
    /// Ask the server to have a LowID source dial our IPv6 (`<lowid 4>`).
    pub const IPV6_CALLBACK_REQUEST: u8 = 0x64;
    /// We accept IPv6 callbacks as a source (no payload).
    pub const IPV6_CALLBACK_OPTIN: u8 = 0x65;
    /// Dial this requester's IPv6: `<ipv6 16><port 2>[<crypt 1><hash 16>]`.
    pub const IPV6_CALLBACKREQUESTED: u8 = 0x26;
    /// NAT-T: ask for a hole punch to a LowID (`<target id 4><our udp port 2>`).
    pub const LOWID_HOLEPUNCH_REQUEST: u8 = 0x60;
    /// NAT-T: the other side's endpoint, 25 to 54 bytes.
    pub const LOWID_HOLEPUNCH_INFO: u8 = 0x61;
    /// NAT-T: the server cannot punch (`<target id 4><reason 1>`).
    pub const LOWID_HOLEPUNCH_FAIL: u8 = 0x62;
    /// NAT callback (eserver, ed2k-server): a LowID asks to be called; also a wake.
    pub const NAT_CALLBACKREQUESTED: u8 = 0x37;
}

/// Client <-> server (UDP, protocol 0xE3).
pub mod server_udp {
    pub const GLOBSEARCHREQ3: u8 = 0x90;
    pub const GLOBSEARCHREQ2: u8 = 0x92;
    pub const GLOBGETSOURCES2: u8 = 0x94;
    pub const GLOBSERVSTATREQ: u8 = 0x96;
    pub const GLOBSERVSTATRES: u8 = 0x97;
    pub const GLOBSEARCHREQ: u8 = 0x98;
    pub const GLOBSEARCHRES: u8 = 0x99;
    pub const GLOBGETSOURCES: u8 = 0x9A;
    pub const GLOBFOUNDSOURCES: u8 = 0x9B;
    pub const GLOBCALLBACKREQ: u8 = 0x9C;
    pub const SERVER_DESC_REQ: u8 = 0xA2;
    pub const SERVER_DESC_RES: u8 = 0xA3;
    /// NAT-T: tells a hole-punching server our UDP endpoint (`<user hash 16>`).
    pub const NATT_KEEPALIVE: u8 = 0x9F;
    /// NAT callback: asks a server to forward our endpoint to a LowID (`<target 4><us 4>`).
    pub const NAT_CALLBACKREQUEST: u8 = 0xA6;
    /// NAT callback: a server forwards a LowID's endpoint to us over UDP.
    pub const NAT_CALLBACKREQUESTED_UDP: u8 = 0xA7;
}

/// Client <-> client (TCP, protocol 0xE3).
pub mod client {
    pub const HELLO: u8 = 0x01;
    pub const SENDINGPART: u8 = 0x46;
    pub const REQUESTPARTS: u8 = 0x47;
    pub const FILEREQANSNOFIL: u8 = 0x48;
    pub const END_OF_DOWNLOAD: u8 = 0x49;
    pub const ASKSHAREDFILES: u8 = 0x4A;
    pub const ASKSHAREDFILESANSWER: u8 = 0x4B;
    pub const HELLOANSWER: u8 = 0x4C;
    pub const MESSAGE: u8 = 0x4E;
    pub const SETREQFILEID: u8 = 0x4F;
    pub const FILESTATUS: u8 = 0x50;
    pub const HASHSETREQUEST: u8 = 0x51;
    pub const HASHSETANSWER: u8 = 0x52;
    pub const STARTUPLOADREQ: u8 = 0x54;
    pub const ACCEPTUPLOADREQ: u8 = 0x55;
    pub const CANCELTRANSFER: u8 = 0x56;
    pub const OUTOFPARTREQS: u8 = 0x57;
    pub const REQUESTFILENAME: u8 = 0x58;
    pub const REQFILENAMEANSWER: u8 = 0x59;
    pub const QUEUERANK: u8 = 0x5C;
    pub const ASKSHAREDDIRS: u8 = 0x5D;
    pub const ASKSHAREDFILESDIR: u8 = 0x5E;
    pub const ASKSHAREDDIRSANS: u8 = 0x5F;
    pub const ASKSHAREDFILESDIRANS: u8 = 0x60;
    pub const ASKSHAREDDENIEDANS: u8 = 0x61;
}

/// eMule extended client <-> client (TCP, protocol 0xC5).
pub mod emule {
    pub const EMULEINFO: u8 = 0x01;
    pub const EMULEINFOANSWER: u8 = 0x02;
    pub const COMPRESSEDPART: u8 = 0x40;
    pub const QUEUERANKING: u8 = 0x60;
    pub const FILEDESC: u8 = 0x61;
    pub const REQUESTSOURCES: u8 = 0x81;
    pub const ANSWERSOURCES: u8 = 0x82;
    pub const REQUESTSOURCES2: u8 = 0x83;
    pub const ANSWERSOURCES2: u8 = 0x84;
    pub const PUBLICKEY: u8 = 0x85;
    pub const SIGNATURE: u8 = 0x86;
    pub const SECIDENTSTATE: u8 = 0x87;
    pub const REQUESTPREVIEW: u8 = 0x90;
    pub const PREVIEWANSWER: u8 = 0x91;
    pub const MULTIPACKET: u8 = 0x92;
    pub const MULTIPACKETANSWER: u8 = 0x93;
    pub const PUBLICIP_REQ: u8 = 0x97;
    pub const PUBLICIP_ANSWER: u8 = 0x98;
    pub const CALLBACK: u8 = 0x99;
    pub const REASKCALLBACKTCP: u8 = 0x9A;
    pub const AICHREQUEST: u8 = 0x9B;
    pub const AICHANSWER: u8 = 0x9C;
    pub const AICHFILEHASHANS: u8 = 0x9D;
    pub const AICHFILEHASHREQ: u8 = 0x9E;
    pub const BUDDYPING: u8 = 0x9F;
    pub const BUDDYPONG: u8 = 0xA0;
    pub const COMPRESSEDPART_I64: u8 = 0xA1;
    pub const SENDINGPART_I64: u8 = 0xA2;
    pub const REQUESTPARTS_I64: u8 = 0xA3;
    pub const MULTIPACKET_EXT: u8 = 0xA4;
    pub const CHATCAPTCHAREQ: u8 = 0xA5;
    pub const CHATCAPTCHARES: u8 = 0xA6;
    pub const FWCHECKUDPREQ: u8 = 0xA7;
    pub const KAD_FWTCPCHECK_ACK: u8 = 0xA8;
    pub const MULTIPACKET_EXT2: u8 = 0xA9;
    pub const MULTIPACKETANSWER_EXT2: u8 = 0xB0;
    pub const HASHSETREQUEST2: u8 = 0xB1;
    pub const HASHSETANSWER2: u8 = 0xB2;
}

/// eMule extended client <-> client (UDP, protocol 0xC5).
pub mod emule_udp {
    pub const REASKFILEPING: u8 = 0x90;
    pub const REASKACK: u8 = 0x91;
    pub const FILENOTFOUND: u8 = 0x92;
    pub const QUEUEFULL: u8 = 0x93;
    pub const REASKCALLBACKUDP: u8 = 0x94;
    pub const DIRECTCALLBACKREQ: u8 = 0x95;
    /// NAT-T: an empty datagram that opens the sender's NAT toward us.
    pub const HOLEPUNCH: u8 = 0xA1;
    /// NAT-T: a Kad buddy tells a rendezvous requester where the node it serves is seen.
    pub const NATT_ENDPOINT_HINT: u8 = 0xAA;
    pub const PORTTEST: u8 = 0xFE;
}

/// Kademlia 2 (UDP, protocol 0xE4). Kad1 opcodes are obsolete and not listed.
pub mod kad {
    pub const BOOTSTRAP_REQ: u8 = 0x01;
    pub const BOOTSTRAP_RES: u8 = 0x09;
    pub const HELLO_REQ: u8 = 0x11;
    pub const HELLO_RES: u8 = 0x19;
    pub const REQ: u8 = 0x21;
    pub const HELLO_RES_ACK: u8 = 0x22;
    pub const RES: u8 = 0x29;
    pub const SEARCH_KEY_REQ: u8 = 0x33;
    pub const SEARCH_SOURCE_REQ: u8 = 0x34;
    pub const SEARCH_NOTES_REQ: u8 = 0x35;
    pub const SEARCH_RES: u8 = 0x3B;
    pub const PUBLISH_KEY_REQ: u8 = 0x43;
    pub const PUBLISH_SOURCE_REQ: u8 = 0x44;
    pub const PUBLISH_NOTES_REQ: u8 = 0x45;
    pub const PUBLISH_RES: u8 = 0x4B;
    pub const PUBLISH_RES_ACK: u8 = 0x4C;
    pub const FIREWALLED_REQ: u8 = 0x50;
    pub const FINDBUDDY_REQ: u8 = 0x51;
    pub const CALLBACK_REQ: u8 = 0x52;
    pub const FIREWALLED2_REQ: u8 = 0x53;
    pub const FIREWALLED_RES: u8 = 0x58;
    pub const FIREWALLED_ACK_RES: u8 = 0x59;
    pub const FINDBUDDY_RES: u8 = 0x5A;
    pub const PING: u8 = 0x60;
    pub const PONG: u8 = 0x61;
    pub const FIREWALLUDP: u8 = 0x62;
    /// Lookup types carried in `REQ`.
    pub const FIND_VALUE: u8 = 0x02;
    pub const STORE: u8 = 0x04;
    pub const FIND_NODE: u8 = 0x0B;
}

/// Well-known file tag IDs (`FT_*`).
pub mod ft {
    pub const FILENAME: u8 = 0x01;
    pub const FILESIZE: u8 = 0x02;
    pub const FILETYPE: u8 = 0x03;
    pub const FILEFORMAT: u8 = 0x04;
    pub const LASTSEENCOMPLETE: u8 = 0x05;
    pub const TRANSFERRED: u8 = 0x08;
    pub const GAPSTART: u8 = 0x09;
    pub const GAPEND: u8 = 0x0A;
    pub const PARTFILENAME: u8 = 0x12;
    pub const STATUS: u8 = 0x14;
    pub const SOURCES: u8 = 0x15;
    pub const DLPRIORITY: u8 = 0x18;
    pub const DL_PREVIEW: u8 = 0x25;
    pub const ULPRIORITY: u8 = 0x19;
    pub const KADLASTPUBLISHKEY: u8 = 0x20;
    pub const KADLASTPUBLISHSRC: u8 = 0x21;
    pub const FLAGS: u8 = 0x22;
    pub const CORRUPTEDPARTS: u8 = 0x24;
    pub const AICH_HASH: u8 = 0x27;
    pub const FILEHASH: u8 = 0x28;
    pub const COMPLETE_SOURCES: u8 = 0x30;
    pub const LASTSHARED: u8 = 0x34;
    pub const AICHHASHSET: u8 = 0x35;
    pub const FILESIZE_HI: u8 = 0x3A;
    pub const ATTRANSFERRED: u8 = 0x50;
    pub const ATREQUESTED: u8 = 0x51;
    pub const ATACCEPTED: u8 = 0x52;
    pub const CATEGORY: u8 = 0x53;
    pub const ATTRANSFERREDHI: u8 = 0x54;
    pub const MEDIA_ARTIST: u8 = 0xD0;
    pub const MEDIA_ALBUM: u8 = 0xD1;
    pub const MEDIA_TITLE: u8 = 0xD2;
    pub const MEDIA_LENGTH: u8 = 0xD3;
    pub const MEDIA_BITRATE: u8 = 0xD4;
    pub const MEDIA_CODEC: u8 = 0xD5;
    pub const FILERATING: u8 = 0xF7;
}

/// Server tag IDs used in server.met / server lists (`ST_*`).
pub mod st {
    pub const SERVERNAME: u8 = 0x01;
    pub const DESCRIPTION: u8 = 0x0B;
    pub const PING: u8 = 0x0C;
    pub const FAIL: u8 = 0x0D;
    pub const PREFERENCE: u8 = 0x0E;
    pub const DYNIP: u8 = 0x85;
    pub const MAXUSERS: u8 = 0x87;
    pub const SOFTFILES: u8 = 0x88;
    pub const HARDFILES: u8 = 0x89;
    pub const LASTPING: u8 = 0x90;
    pub const VERSION: u8 = 0x91;
    pub const UDPFLAGS: u8 = 0x92;
    pub const AUXPORTSLIST: u8 = 0x93;
    pub const LOWIDUSERS: u8 = 0x94;
    pub const UDPKEY: u8 = 0x95;
    pub const UDPKEYIP: u8 = 0x96;
    pub const TCPPORTOBFUSCATION: u8 = 0x97;
    pub const UDPPORTOBFUSCATION: u8 = 0x98;
    /// The server's verdict on our IPv6: bit 0 held, bit 1 reachable, bit 2 probed.
    pub const IPV6_STATUS: u8 = 0xAB;
    /// Bit 0: the server takes `IPV6_CALLBACK_REQUEST`.
    pub const IPV6_CALLBACK: u8 = 0xAA;
}
