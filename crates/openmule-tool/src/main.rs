//! `openmule-tool`: small developer utility.
//!
//! ```text
//! openmule-tool hash <file>...         print ed2k links (with AICH) for files
//! openmule-tool dump <file>            decode server.met / known.met / *.part.met /
//!                                      clients.met / nodes.dat (detected by name)
//! openmule-tool link <ed2k-link>       parse and pretty-print a link
//! ```

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use openmule_proto::link::{Ed2kLink, FileLink};
use openmule_proto::{AichHasher, Ed2kHasher};
use openmule_storage::{credits, known_met, part_met, server_met};

type Res = Result<(), Box<dyn std::error::Error>>;

fn hash(path: &Path) -> Res {
    let mut f = File::open(path)?;
    let (mut md4, mut aich) = (Ed2kHasher::new(), AichHasher::new());
    let mut buf = vec![0u8; 1 << 20];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        md4.update(&buf[..n]);
        aich.update(&buf[..n]);
        size += n as u64;
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let link = Ed2kLink::File(FileLink {
        name,
        size,
        hash: md4.finish().file,
        aich: (size > 0).then(|| aich.finish()),
        part_hashes: Vec::new(),
        sources: Vec::new(),
    });
    println!("{link}");
    Ok(())
}

fn dump(path: &Path) -> Res {
    let data = std::fs::read(path)?;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if name.ends_with(".part.met") {
        let p = part_met::parse(&data)?;
        println!(
            "{} ({:?} bytes) hash {}",
            p.name().unwrap_or("?"),
            p.size(),
            p.hash
        );
        println!(
            "missing {} bytes in {} gaps",
            p.missing_bytes(),
            p.gaps.len()
        );
    } else if name == "server.met" {
        for s in server_met::parse(&data)? {
            let host = s.dyn_ip().map_or_else(|| s.ip.to_string(), str::to_owned);
            println!("{host}:{}\t{}", s.port, s.name().unwrap_or(""));
        }
    } else if name == "known.met" {
        for f in known_met::parse(&data)? {
            println!("{}\t{:?}\t{}", f.hash, f.size(), f.name().unwrap_or("?"));
        }
    } else if name == "clients.met" {
        for c in credits::parse(&data)? {
            let (up, down, ratio) = (c.uploaded, c.downloaded, c.score_ratio());
            println!("{}\tup {up}\tdown {down}\tratio {ratio:.2}", c.user_hash);
        }
    } else if name.ends_with("nodes.dat") {
        let n = openmule_kad::nodes_dat::parse(&data)?;
        println!(
            "nodes.dat v{} bootstrap={} contacts={}",
            n.version,
            n.bootstrap,
            n.contacts.len()
        );
        for c in n.contacts.iter().take(20) {
            println!(
                "{}\t{}:{}/{}\tv{}",
                c.id, c.ip, c.udp_port, c.tcp_port, c.version
            );
        }
    } else {
        return Err(format!("don't know how to decode {name}").into());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((cmd, rest)) if cmd == "hash" && !rest.is_empty() => {
            rest.iter().try_for_each(|p| hash(Path::new(p)))
        }
        Some((cmd, [p])) if cmd == "dump" => dump(Path::new(p)),
        Some((cmd, [l])) if cmd == "link" => l
            .parse::<Ed2kLink>()
            .map(|l| println!("{l:#?}"))
            .map_err(Into::into),
        _ => {
            eprintln!("usage: openmule-tool hash <file>... | dump <file> | link <ed2k-link>");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
