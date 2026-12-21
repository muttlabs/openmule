//! Kad2 messages (`0xE4 opcode payload`), as eMule 0.50a+/aMule 2.3+ send them.

use std::net::Ipv4Addr;

use openmule_proto::io::{Reader, Writer};
use openmule_proto::opcodes::{kad as op, proto};
use openmule_proto::packet::Packet;
use openmule_proto::tag::{Form, Tag};

use crate::nodes_dat::Contact;
use crate::{Error, KADEMLIA_VERSION, KadId, Result};

/// Kad tag names (single-byte ids).
pub mod tags {
    pub const FILENAME: u8 = 0x01;
    pub const FILESIZE: u8 = 0x02;
    pub const FILETYPE: u8 = 0x03;
    pub const DESCRIPTION: u8 = 0x0B;
    pub const SOURCES: u8 = 0x15;
    pub const COMPLETE_SOURCES: u8 = 0x30;
    pub const PUBLISHINFO: u8 = 0x33;
    pub const KADMISCOPTIONS: u8 = 0xF2;
    pub const FILERATING: u8 = 0xF7;
    pub const ENCRYPTION: u8 = 0xF3;
    pub const BUDDYHASH: u8 = 0xF8;
    pub const SERVERPORT: u8 = 0xFA;
    pub const SERVERIP: u8 = 0xFB;
    pub const SOURCEUPORT: u8 = 0xFC;
    pub const SOURCEPORT: u8 = 0xFD;
    pub const SOURCEIP: u8 = 0xFE;
    pub const SOURCETYPE: u8 = 0xFF;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hello {
    pub id: KadId,
    pub tcp_port: u16,
    pub version: u8,
    pub tags: Vec<Tag>,
}

impl Hello {
    fn tag_u64(&self, id: u8) -> Option<u64> {
        self.tags
            .iter()
            .find(|t| t.id_of() == Some(id))
            .and_then(Tag::as_u64)
    }
    /// Internal UDP port, when the node reports one (otherwise the source port is used).
    pub fn udp_port(&self) -> Option<u16> {
        self.tag_u64(tags::SOURCEUPORT).map(|p| p as u16)
    }
    /// The node wants a `HELLO_RES_ACK`.
    pub fn wants_ack(&self) -> bool {
        self.tag_u64(tags::KADMISCOPTIONS)
            .is_some_and(|o| o & 4 != 0)
    }
    /// The node says it is UDP-firewalled (and should not be added to routing tables).
    pub fn udp_firewalled(&self) -> bool {
        self.tag_u64(tags::KADMISCOPTIONS)
            .is_some_and(|o| o & 1 != 0)
    }
}

/// A search answer: the file hash (keyword search) or user hash (source search) + tags.
pub type Answer = (KadId, Vec<Tag>);

#[derive(Debug, Clone, PartialEq)]
pub enum KadMsg {
    BootstrapReq,
    BootstrapRes {
        id: KadId,
        tcp_port: u16,
        version: u8,
        contacts: Vec<Contact>,
    },
    HelloReq(Hello),
    HelloRes(Hello),
    HelloResAck {
        id: KadId,
    },
    /// Find-node: `kind` = number of contacts wanted (2 find value, 4 store, 11 find node).
    Req {
        kind: u8,
        target: KadId,
        receiver: KadId,
    },
    Res {
        target: KadId,
        contacts: Vec<Contact>,
    },
    SearchKeyReq {
        target: KadId,
        start: u16,
        expr: Option<Vec<u8>>,
    },
    SearchSourceReq {
        target: KadId,
        start: u16,
        size: u64,
    },
    /// Comments and ratings others published for a file.
    SearchNotesReq {
        target: KadId,
        size: u64,
    },
    SearchRes {
        sender: KadId,
        target: KadId,
        answers: Vec<Answer>,
    },
    PublishKeyReq {
        target: KadId,
        entries: Vec<Answer>,
    },
    PublishSourceReq {
        target: KadId,
        source: KadId,
        tags: Vec<Tag>,
    },
    /// Our comment/rating for a file; `source` is our Kad ID.
    PublishNotesReq {
        target: KadId,
        source: KadId,
        tags: Vec<Tag>,
    },
    PublishRes {
        target: KadId,
        load: u8,
    },
    Ping,
    Pong {
        udp_port: u16,
    },
    Firewalled2Req {
        tcp_port: u16,
        user_hash: KadId,
        options: u8,
    },
    FirewalledRes {
        ip: Ipv4Addr,
    },
    FirewalledAckRes,
    /// UDP firewall check probe, sent to the port a client asked us to test over TCP
    /// (`OP_FWCHECKUDPREQ`); `error` is set when the result may be biased.
    FirewallUdp {
        error: u8,
        port: u16,
    },
    /// A firewalled node looks for a buddy: `target` is its ID with every bit flipped.
    FindBuddyReq {
        target: KadId,
        user: KadId,
        tcp_port: u16,
        /// Connect options: crypt bits, 0x80 uTP and 0x40 QUIC NAT-T (absent in old nodes).
        options: u8,
    },
    FindBuddyRes {
        target: KadId,
        user: KadId,
        tcp_port: u16,
        options: u8,
    },
    /// Relay to the firewalled node whose buddy ID is `buddy`: connect to the sender.
    CallbackReq {
        buddy: KadId,
        file: KadId,
        tcp_port: u16,
    },
    Unknown(u8),
}

fn contact(r: &mut Reader<'_>) -> Result<Contact> {
    Ok(Contact {
        id: KadId::read(r)?,
        ip: Ipv4Addr::from(r.u32()?),
        udp_port: r.u16()?,
        tcp_port: r.u16()?,
        version: r.u8()?,
        udp_key: None,
        verified: false,
    })
}

fn write_contact(w: &mut Writer, c: &Contact) {
    c.id.write(w);
    w.u32(u32::from(c.ip))
        .u16(c.udp_port)
        .u16(c.tcp_port)
        .u8(c.version);
}

fn read_tags_u8(r: &mut Reader<'_>) -> Result<Vec<Tag>> {
    let n = r.u8()?;
    (0..n).map(|_| Tag::read_kad(r)).collect()
}

fn write_tags_u8(w: &mut Writer, tags: &[Tag]) -> Result<()> {
    w.u8(u8::try_from(tags.len()).map_err(|_| Error::TooLarge(tags.len()))?);
    for t in tags {
        t.write(w, Form::Kad)?;
    }
    Ok(())
}

fn hello(r: &mut Reader<'_>) -> Result<Hello> {
    Ok(Hello {
        id: KadId::read(r)?,
        tcp_port: r.u16()?,
        version: r.u8()?,
        tags: read_tags_u8(r)?,
    })
}

impl KadMsg {
    pub fn decode(p: &Packet) -> Result<Self> {
        if p.proto != proto::KADEMLIA {
            return Err(Error::Unsupported(p.proto));
        }
        let mut r = Reader::new(&p.payload);
        Ok(match p.opcode {
            op::BOOTSTRAP_REQ => KadMsg::BootstrapReq,
            op::BOOTSTRAP_RES => {
                let (id, tcp_port, version) = (KadId::read(&mut r)?, r.u16()?, r.u8()?);
                let n = r.u16()?;
                let contacts = (0..n).map(|_| contact(&mut r)).collect::<Result<_>>()?;
                KadMsg::BootstrapRes {
                    id,
                    tcp_port,
                    version,
                    contacts,
                }
            }
            op::HELLO_REQ => KadMsg::HelloReq(hello(&mut r)?),
            op::HELLO_RES => KadMsg::HelloRes(hello(&mut r)?),
            op::HELLO_RES_ACK => KadMsg::HelloResAck {
                id: KadId::read(&mut r)?,
            },
            op::REQ => KadMsg::Req {
                kind: r.u8()? & 0x1F,
                target: KadId::read(&mut r)?,
                receiver: KadId::read(&mut r)?,
            },
            op::RES => {
                let target = KadId::read(&mut r)?;
                let n = r.u8()?;
                KadMsg::Res {
                    target,
                    contacts: (0..n).map(|_| contact(&mut r)).collect::<Result<_>>()?,
                }
            }
            op::SEARCH_KEY_REQ => {
                let target = KadId::read(&mut r)?;
                let start = r.u16()?;
                let expr = (start & 0x8000 != 0).then(|| r.rest().to_vec());
                KadMsg::SearchKeyReq {
                    target,
                    start: start & 0x7FFF,
                    expr,
                }
            }
            op::SEARCH_SOURCE_REQ => KadMsg::SearchSourceReq {
                target: KadId::read(&mut r)?,
                start: r.u16()? & 0x7FFF,
                size: r.u64()?,
            },
            op::SEARCH_NOTES_REQ => KadMsg::SearchNotesReq {
                target: KadId::read(&mut r)?,
                size: r.u64()?,
            },
            op::SEARCH_RES => {
                let (sender, target) = (KadId::read(&mut r)?, KadId::read(&mut r)?);
                let n = r.u16()?;
                let answers = (0..n)
                    .map(|_| Ok((KadId::read(&mut r)?, read_tags_u8(&mut r)?)))
                    .collect::<Result<_>>()?;
                KadMsg::SearchRes {
                    sender,
                    target,
                    answers,
                }
            }
            op::PUBLISH_KEY_REQ => {
                let target = KadId::read(&mut r)?;
                let n = r.u16()?;
                let entries = (0..n)
                    .map(|_| Ok((KadId::read(&mut r)?, read_tags_u8(&mut r)?)))
                    .collect::<Result<_>>()?;
                KadMsg::PublishKeyReq { target, entries }
            }
            op::PUBLISH_SOURCE_REQ => KadMsg::PublishSourceReq {
                target: KadId::read(&mut r)?,
                source: KadId::read(&mut r)?,
                tags: read_tags_u8(&mut r)?,
            },
            op::PUBLISH_NOTES_REQ => KadMsg::PublishNotesReq {
                target: KadId::read(&mut r)?,
                source: KadId::read(&mut r)?,
                tags: read_tags_u8(&mut r)?,
            },
            op::PUBLISH_RES => KadMsg::PublishRes {
                target: KadId::read(&mut r)?,
                load: r.u8().unwrap_or(0),
            },
            op::PING => KadMsg::Ping,
            op::PONG => KadMsg::Pong { udp_port: r.u16()? },
            op::FIREWALLED2_REQ => KadMsg::Firewalled2Req {
                tcp_port: r.u16()?,
                user_hash: KadId::read(&mut r)?,
                options: r.u8()?,
            },
            op::FIREWALLED_RES => KadMsg::FirewalledRes {
                ip: Ipv4Addr::from(r.u32()?),
            },
            op::FIREWALLED_ACK_RES => KadMsg::FirewalledAckRes,
            op::FIREWALLUDP => KadMsg::FirewallUdp {
                error: r.u8()?,
                port: r.u16()?,
            },
            op::FINDBUDDY_REQ => KadMsg::FindBuddyReq {
                target: KadId::read(&mut r)?,
                user: KadId::read(&mut r)?,
                tcp_port: r.u16()?,
                options: r.u8().unwrap_or(0),
            },
            op::FINDBUDDY_RES => KadMsg::FindBuddyRes {
                target: KadId::read(&mut r)?,
                user: KadId::read(&mut r)?,
                tcp_port: r.u16()?,
                options: r.u8().unwrap_or(0),
            },
            op::CALLBACK_REQ => KadMsg::CallbackReq {
                buddy: KadId::read(&mut r)?,
                file: KadId::read(&mut r)?,
                tcp_port: r.u16()?,
            },
            other => KadMsg::Unknown(other),
        })
    }

    pub fn encode(&self) -> Result<Packet> {
        let mut w = Writer::new();
        let opcode = match self {
            KadMsg::BootstrapReq => op::BOOTSTRAP_REQ,
            KadMsg::BootstrapRes {
                id,
                tcp_port,
                version,
                contacts,
            } => {
                id.write(&mut w);
                w.u16(*tcp_port).u8(*version).u16(contacts.len() as u16);
                contacts.iter().for_each(|c| write_contact(&mut w, c));
                op::BOOTSTRAP_RES
            }
            KadMsg::HelloReq(h) | KadMsg::HelloRes(h) => {
                h.id.write(&mut w);
                w.u16(h.tcp_port).u8(h.version);
                write_tags_u8(&mut w, &h.tags)?;
                if matches!(self, KadMsg::HelloReq(_)) {
                    op::HELLO_REQ
                } else {
                    op::HELLO_RES
                }
            }
            KadMsg::HelloResAck { id } => {
                id.write(&mut w);
                w.u8(0);
                op::HELLO_RES_ACK
            }
            KadMsg::Req {
                kind,
                target,
                receiver,
            } => {
                w.u8(*kind);
                target.write(&mut w);
                receiver.write(&mut w);
                op::REQ
            }
            KadMsg::Res { target, contacts } => {
                target.write(&mut w);
                w.u8(contacts.len() as u8);
                contacts.iter().for_each(|c| write_contact(&mut w, c));
                op::RES
            }
            KadMsg::SearchKeyReq {
                target,
                start,
                expr,
            } => {
                target.write(&mut w);
                w.u16(*start | if expr.is_some() { 0x8000 } else { 0 });
                if let Some(e) = expr {
                    w.bytes(e);
                }
                op::SEARCH_KEY_REQ
            }
            KadMsg::SearchSourceReq {
                target,
                start,
                size,
            } => {
                target.write(&mut w);
                w.u16(*start).u64(*size);
                op::SEARCH_SOURCE_REQ
            }
            KadMsg::SearchNotesReq { target, size } => {
                target.write(&mut w);
                w.u64(*size);
                op::SEARCH_NOTES_REQ
            }
            KadMsg::SearchRes {
                sender,
                target,
                answers,
            } => {
                sender.write(&mut w);
                target.write(&mut w);
                w.u16(answers.len() as u16);
                for (id, tags) in answers {
                    id.write(&mut w);
                    write_tags_u8(&mut w, tags)?;
                }
                op::SEARCH_RES
            }
            KadMsg::PublishKeyReq { target, entries } => {
                target.write(&mut w);
                w.u16(entries.len() as u16);
                for (id, tags) in entries {
                    id.write(&mut w);
                    write_tags_u8(&mut w, tags)?;
                }
                op::PUBLISH_KEY_REQ
            }
            KadMsg::PublishSourceReq {
                target,
                source,
                tags,
            } => {
                target.write(&mut w);
                source.write(&mut w);
                write_tags_u8(&mut w, tags)?;
                op::PUBLISH_SOURCE_REQ
            }
            KadMsg::PublishNotesReq {
                target,
                source,
                tags,
            } => {
                target.write(&mut w);
                source.write(&mut w);
                write_tags_u8(&mut w, tags)?;
                op::PUBLISH_NOTES_REQ
            }
            KadMsg::PublishRes { target, load } => {
                target.write(&mut w);
                w.u8(*load);
                op::PUBLISH_RES
            }
            KadMsg::Ping => op::PING,
            KadMsg::Pong { udp_port } => {
                w.u16(*udp_port);
                op::PONG
            }
            KadMsg::Firewalled2Req {
                tcp_port,
                user_hash,
                options,
            } => {
                w.u16(*tcp_port);
                user_hash.write(&mut w);
                w.u8(*options);
                op::FIREWALLED2_REQ
            }
            KadMsg::FirewalledRes { ip } => {
                w.u32(u32::from(*ip));
                op::FIREWALLED_RES
            }
            KadMsg::FirewalledAckRes => op::FIREWALLED_ACK_RES,
            KadMsg::FirewallUdp { error, port } => {
                w.u8(*error);
                w.u16(*port);
                op::FIREWALLUDP
            }
            KadMsg::FindBuddyReq {
                target,
                user,
                tcp_port,
                options,
            } => {
                target.write(&mut w);
                user.write(&mut w);
                w.u16(*tcp_port).u8(*options);
                op::FINDBUDDY_REQ
            }
            KadMsg::FindBuddyRes {
                target,
                user,
                tcp_port,
                options,
            } => {
                target.write(&mut w);
                user.write(&mut w);
                w.u16(*tcp_port).u8(*options);
                op::FINDBUDDY_RES
            }
            KadMsg::CallbackReq {
                buddy,
                file,
                tcp_port,
            } => {
                buddy.write(&mut w);
                file.write(&mut w);
                w.u16(*tcp_port);
                op::CALLBACK_REQ
            }
            KadMsg::Unknown(o) => *o,
        };
        Ok(Packet::new(proto::KADEMLIA, opcode, w.into_inner()))
    }
}

/// Our hello: TCP port, Kad version, internal UDP port, and the misc options
/// (`ack` = request `HELLO_RES_ACK`; firewalled flags).
pub fn my_hello(
    id: KadId,
    tcp_port: u16,
    udp_port: u16,
    ack: bool,
    tcp_fw: bool,
    udp_fw: bool,
) -> Hello {
    use openmule_proto::tag::TagValue;
    let mut tags = vec![Tag::id(tags::SOURCEUPORT, TagValue::U16(udp_port))];
    if ack || tcp_fw || udp_fw {
        let opts = u8::from(ack) << 2 | u8::from(tcp_fw) << 1 | u8::from(udp_fw);
        tags.push(Tag::id(tags::KADMISCOPTIONS, TagValue::U8(opts)));
    }
    Hello {
        id,
        tcp_port,
        version: KADEMLIA_VERSION,
        tags,
    }
}

/// Reads a tag from a Kad search answer.
pub fn tag_u64(tags: &[Tag], id: u8) -> Option<u64> {
    tags.iter()
        .find(|t| t.id_of() == Some(id))
        .and_then(Tag::as_u64)
}

pub fn tag_str(tags: &[Tag], id: u8) -> Option<&str> {
    tags.iter()
        .find(|t| t.id_of() == Some(id))
        .and_then(Tag::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let id = KadId(42);
        let msgs = [
            KadMsg::HelloReq(my_hello(id, 4662, 4672, true, false, true)),
            KadMsg::Req {
                kind: 0x0B,
                target: KadId(7),
                receiver: id,
            },
            KadMsg::SearchSourceReq {
                target: KadId(9),
                start: 0,
                size: 12345,
            },
            KadMsg::SearchKeyReq {
                target: KadId(9),
                start: 0,
                expr: Some(vec![1, 3, 0, b'a', b'b', b'c']),
            },
            KadMsg::Pong { udp_port: 4672 },
            KadMsg::SearchNotesReq {
                target: KadId(3),
                size: 99,
            },
            KadMsg::PublishNotesReq {
                target: KadId(3),
                source: id,
                tags: vec![Tag::id(
                    tags::FILERATING,
                    openmule_proto::tag::TagValue::U8(4),
                )],
            },
            KadMsg::FirewallUdp {
                error: 0,
                port: 4672,
            },
            KadMsg::FindBuddyReq {
                target: KadId(!42),
                user: KadId(5),
                tcp_port: 4662,
                options: 0xC3,
            },
            KadMsg::FindBuddyRes {
                target: KadId(!42),
                user: KadId(6),
                tcp_port: 4662,
                options: 3,
            },
            KadMsg::CallbackReq {
                buddy: KadId(!42),
                file: KadId(8),
                tcp_port: 4662,
            },
        ];
        // eMule's KADEMLIA_CALLBACK_REQ: buddy ID, file ID, TCP port = 34 bytes.
        let cb = KadMsg::CallbackReq {
            buddy: KadId(1),
            file: KadId(2),
            tcp_port: 3,
        };
        assert_eq!(cb.encode().unwrap().payload.len(), 34);
        for m in msgs {
            assert_eq!(KadMsg::decode(&m.encode().unwrap()).unwrap(), m);
        }
    }
}
