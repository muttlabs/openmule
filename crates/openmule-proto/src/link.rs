//! `ed2k://` links.
//!
//! ```text
//! ed2k://|file|<name>|<size>|<md4 hex>|[h=<aich b32>|][p=<md4>:<md4>...|]/[|sources,<ip>:<port>,...|/]
//! ed2k://|server|<host>|<port>|/
//! ed2k://|serverlist|<url>|/
//! ed2k://|nodeslist|<url>|/
//! ```
//! Names are percent-encoded UTF-8.

use std::fmt;
use std::str::FromStr;

use crate::{AichHash, Error, MAX_FILE_SIZE, Md4Hash};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLink {
    pub name: String,
    pub size: u64,
    pub hash: Md4Hash,
    pub aich: Option<AichHash>,
    pub part_hashes: Vec<Md4Hash>,
    /// `host:port` pairs from the `sources,` section (hosts may be DNS names).
    pub sources: Vec<(String, u16)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ed2kLink {
    File(FileLink),
    Server { host: String, port: u16 },
    ServerList { url: String },
    NodesList { url: String },
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    crate::tag::decode_str(&out)
}

pub fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|c| match c {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'('
            | b')'
            | b'['
            | b']'
            | b'!'
            | b'\''
            | b','
            | b'+' => (c as char).to_string(),
            _ => format!("%{c:02X}"),
        })
        .collect()
}

fn parse_port(s: &str) -> Result<u16, Error> {
    match s.parse::<u16>() {
        Ok(p) if p != 0 => Ok(p),
        _ => Err(Error::Invalid("port")),
    }
}

impl FromStr for Ed2kLink {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        let s = s.trim();
        let body = s
            .get(..7)
            .filter(|p| p.eq_ignore_ascii_case("ed2k://"))
            .map(|_| &s[7..])
            .ok_or(Error::Invalid("not an ed2k:// link"))?;
        let f: Vec<&str> = body.split('|').collect();
        if f.first() != Some(&"") || f.len() < 3 {
            return Err(Error::Invalid("malformed link"));
        }
        match f[1].to_ascii_lowercase().as_str() {
            "file" => {
                if f.len() < 5 {
                    return Err(Error::Invalid("file link needs name|size|hash"));
                }
                let name = percent_decode(f[2]);
                let size: u64 = f[3].parse().map_err(|_| Error::Invalid("size"))?;
                if name.is_empty() || size == 0 || size > MAX_FILE_SIZE {
                    return Err(Error::Invalid("name or size out of range"));
                }
                let mut link = FileLink {
                    name,
                    size,
                    hash: f[4].parse()?,
                    aich: None,
                    part_hashes: Vec::new(),
                    sources: Vec::new(),
                };
                for opt in &f[5..] {
                    if let Some(h) = opt.strip_prefix("h=") {
                        link.aich = Some(h.parse()?);
                    } else if let Some(p) = opt.strip_prefix("p=") {
                        link.part_hashes =
                            p.split(':').map(str::parse).collect::<Result<_, _>>()?;
                    } else if let Some(src) = opt.strip_prefix("sources,") {
                        for hp in src.split(',').filter(|x| !x.is_empty()) {
                            let (h, p) = hp.rsplit_once(':').ok_or(Error::Invalid("source"))?;
                            link.sources.push((h.to_owned(), parse_port(p)?));
                        }
                    }
                    // Unknown options ("s=" HTTP sources, "/") are ignored.
                }
                Ok(Ed2kLink::File(link))
            }
            "server" if f.len() >= 4 => Ok(Ed2kLink::Server {
                host: f[2].to_owned(),
                port: parse_port(f[3])?,
            }),
            "serverlist" => Ok(Ed2kLink::ServerList {
                url: f[2].to_owned(),
            }),
            "nodeslist" => Ok(Ed2kLink::NodesList {
                url: f[2].to_owned(),
            }),
            _ => Err(Error::Invalid("unknown link type")),
        }
    }
}

impl fmt::Display for Ed2kLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ed2kLink::File(l) => {
                write!(
                    f,
                    "ed2k://|file|{}|{}|{}|",
                    percent_encode(&l.name),
                    l.size,
                    l.hash
                )?;
                if let Some(a) = l.aich {
                    write!(f, "h={a}|")?;
                }
                if !l.part_hashes.is_empty() {
                    let p: Vec<String> = l.part_hashes.iter().map(Md4Hash::to_string).collect();
                    write!(f, "p={}|", p.join(":"))?;
                }
                f.write_str("/")?;
                if !l.sources.is_empty() {
                    let s: Vec<String> =
                        l.sources.iter().map(|(h, p)| format!("{h}:{p}")).collect();
                    write!(f, "|sources,{}|/", s.join(","))?;
                }
                Ok(())
            }
            Ed2kLink::Server { host, port } => write!(f, "ed2k://|server|{host}|{port}|/"),
            Ed2kLink::ServerList { url } => write!(f, "ed2k://|serverlist|{url}|/"),
            Ed2kLink::NodesList { url } => write!(f, "ed2k://|nodeslist|{url}|/"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "31d6cfe0d16ae931b73c59d7e0c089c0";

    #[test]
    fn parses_file_link_with_options() {
        let s = format!(
            "ED2K://|file|My%20Song%C3%B1.mp3|1234|{H}|h=VGMT4NSHA2AWVOR6EVYXQUGCNSONBWE5|/|sources,1.2.3.4:4662,host.example:4672|/"
        );
        let Ed2kLink::File(l) = s.parse().unwrap() else {
            panic!("not a file link")
        };
        assert_eq!(l.name, "My Songñ.mp3");
        assert_eq!(l.size, 1234);
        assert_eq!(l.hash.to_string(), H);
        assert!(l.aich.is_some());
        assert_eq!(
            l.sources,
            [("1.2.3.4".into(), 4662), ("host.example".into(), 4672)]
        );
        // Display then parse again is lossless.
        let again: Ed2kLink = Ed2kLink::File(l.clone()).to_string().parse().unwrap();
        assert_eq!(again, Ed2kLink::File(l));
    }

    #[test]
    fn parses_other_links() {
        assert_eq!(
            "ed2k://|server|10.0.0.1|4661|/"
                .parse::<Ed2kLink>()
                .unwrap(),
            Ed2kLink::Server {
                host: "10.0.0.1".into(),
                port: 4661
            }
        );
        assert!(matches!(
            "ed2k://|nodeslist|http://x/nodes.dat|/"
                .parse::<Ed2kLink>()
                .unwrap(),
            Ed2kLink::NodesList { .. }
        ));
    }

    #[test]
    fn rejects_bad_links() {
        for bad in [
            "http://x",
            "ed2k://|file|a|0|31d6cfe0d16ae931b73c59d7e0c089c0|/",
            "ed2k://|file|a|10|nothex|/",
            "ed2k://|server|h|0|/",
            "ed2k://|bogus|x|/",
        ] {
            assert!(bad.parse::<Ed2kLink>().is_err(), "{bad}");
        }
    }
}
