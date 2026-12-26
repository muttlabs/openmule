//! Why others can or can't connect to us, and what to do about it. The tests from outside
//! are the networks' own: the eD2K server connects back to our TCP port at login, and Kad
//! nodes try both ports, so no other service is asked.

use std::net::Ipv4Addr;
use std::time::Duration;

use serde::Serialize;

use crate::Engine;

/// Kad's test may take this long to tell that nobody got through.
pub(crate) const TEST_TIME: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    Bad,
    /// Not tested yet, or nobody to test it.
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub outcome: Outcome,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnosis {
    pub verdict: String,
    pub outcome: Outcome,
    pub checks: Vec<Check>,
    /// What to do, the likeliest first; three at most.
    pub fixes: Vec<String>,
}

/// What we know about the connection.
#[derive(Debug, Clone, Default)]
struct Facts {
    tcp: u16,
    udp: u16,
    /// High ID or not, when logged in to a server.
    server: Option<bool>,
    kad: bool,
    kad_connected: bool,
    /// Kad nodes reached the port; `None` while testing.
    kad_tcp: Option<bool>,
    kad_udp: Option<bool>,
    upnp: bool,
    mapped: Option<bool>,
    router_ip: Option<Ipv4Addr>,
    public_ip: Option<Ipv4Addr>,
    local_ip: Option<Ipv4Addr>,
    vpn_down: bool,
    container: bool,
}

/// Addresses providers share among homes (RFC 6598).
fn is_shared(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

fn diagnose(f: &Facts) -> Diagnosis {
    use Outcome::{Bad, Ok, Unknown};
    let online = f.server.is_some() || f.kad_connected;
    // One test that got through is proof; a failure counts only when none did.
    let tcp = match (f.server, f.kad_tcp.filter(|_| f.kad_connected)) {
        (Some(true), _) | (_, Some(true)) => Ok,
        (Some(false), _) | (_, Some(false)) => Bad,
        _ => Unknown,
    };
    let udp = match f.kad_udp.filter(|_| f.kad_connected) {
        Some(true) => Ok,
        Some(false) => Bad,
        None => Unknown,
    };
    let mut checks = Vec::new();
    let mut check = |name: String, outcome, detail: &str| {
        checks.push(Check {
            name,
            outcome,
            detail: detail.into(),
        });
    };
    check(
        "Connection to the networks".into(),
        if online { Ok } else { Bad },
        match (f.vpn_down, f.server.is_some(), f.kad_connected) {
            (true, ..) => "Stopped: the network address openmule is bound to is gone.",
            (_, true, true) => "Connected to a server and to Kad.",
            (_, true, false) => "Connected to a server.",
            (_, false, true) => "Connected to Kad.",
            _ => "No server or Kad node answers.",
        },
    );
    check(
        format!("TCP port {}", f.tcp),
        tcp,
        match tcp {
            Ok => "Reached from outside: others can connect to you.",
            Bad => "Nobody could reach it from outside.",
            Unknown => "Not tested yet.",
        },
    );
    check(
        format!("UDP port {}", f.udp),
        udp,
        match udp {
            Ok => "Reached from outside.",
            Bad => "Nobody could reach it from outside.",
            Unknown if !f.kad => "Only Kad tests it, and Kad is turned off.",
            Unknown => "Not tested yet.",
        },
    );
    let open = tcp == Ok && udp != Bad;
    check(
        "Router".into(),
        match f.mapped {
            Some(true) => Ok,
            Some(false) if open => Ok,
            Some(false) => Bad,
            None => Unknown,
        },
        match f.mapped {
            Some(true) => "It opened the ports by itself.",
            Some(false) if open => "It does not open ports by itself, but they are open.",
            Some(false) => "It did not open the ports by itself.",
            None if f.upnp => "Not tested yet.",
            None => "Opening ports automatically is turned off.",
        },
    );
    let shared = f.router_ip.is_some_and(is_shared);
    let nested = f.router_ip.is_some_and(|ip| ip.is_private());
    let elsewhere = matches!((f.router_ip, f.public_ip), (Some(r), Some(p)) if r != p);
    check(
        "Public address".into(),
        match (f.public_ip, f.router_ip) {
            _ if tcp == Ok => Ok,
            _ if shared || nested || elsewhere => Bad,
            (Some(_), Some(_)) => Ok,
            _ => Unknown,
        },
        &match (f.router_ip, f.public_ip) {
            (Some(r), _) if shared => {
                format!("Your router has {r}, an address your provider shares among several homes.")
            }
            (Some(r), _) if nested => {
                format!(
                    "Your router has {r}, a private address: there is another router before it."
                )
            }
            (Some(r), Some(p)) if elsewhere => {
                format!("You go out as {p}, but your router has {r}. Is a VPN on?")
            }
            (_, Some(p)) => format!("{p}"),
            _ => "Not known yet.".into(),
        },
    );

    let mut fixes: Vec<String> = Vec::new();
    let (tcp_port, udp_port) = (f.tcp, f.udp);
    if f.vpn_down {
        fixes.push("Reconnect your VPN: openmule resumes by itself. Or clear the address under Settings → Network and ports.".into());
    } else if !online {
        fixes.push("Press Connect, or check your Internet connection and firewall.".into());
    } else if tcp == Bad || udp == Bad {
        let forward = match f.local_ip.filter(|_| !f.container) {
            Some(ip) => format!(
                "On your router's page, forward TCP port {tcp_port} and UDP port {udp_port} to {ip}, this computer."
            ),
            None => format!(
                "On your router's page, forward TCP port {tcp_port} and UDP port {udp_port} to the computer that runs openmule."
            ),
        };
        if f.container {
            fixes.push(format!(
                "openmule runs in a container: publish both ports with the same numbers (-p {tcp_port}:{tcp_port} -p {udp_port}:{udp_port}/udp)."
            ));
        }
        if shared {
            fixes.push("Ask your provider for a public IPv4 address of your own (they may call it leaving CGNAT). Opening ports is no use until then.".into());
            fixes.push("Or use a VPN that offers port forwarding.".into());
        } else if nested {
            fixes.push("Set the first router to bridge mode, or forward the ports on it too, to the second one. With only one router at home, your provider shares its address: ask for a public IPv4 address.".into());
        } else if elsewhere {
            fixes.push("With a VPN, the ports have to be opened by the VPN: use one with port forwarding and put its port in Settings → Network and ports.".into());
        } else if f.mapped == Some(true) {
            fixes.push("The router is ready, so look at this computer: let openmule accept incoming connections in its firewall or antivirus.".into());
            fixes.push(forward);
        } else {
            if !f.upnp && !f.container {
                fixes.push("Turn on “Open ports on the router automatically” under Settings → Network and ports.".into());
            } else if !f.container {
                fixes.push("Turn on UPnP on your router's page and test again.".into());
            }
            fixes.push(forward);
            fixes.push(match f.public_ip {
                Some(ip) => format!("If it still fails, look for the Internet address on your router's page. If it isn't {ip}, your provider shares it: ask for a public IPv4 address."),
                None => "If it still fails, let openmule accept incoming connections in this computer's firewall or antivirus.".into(),
            });
        }
        fixes.truncate(3);
    }
    let (outcome, verdict) = if !online {
        (Bad, "openmule is not connected.")
    } else if tcp == Bad {
        (
            Bad,
            "Downloads work, but others can't connect to you: you get fewer sources and wait longer.",
        )
    } else if udp == Bad {
        (
            Bad,
            "Others can connect to you, but Kad can't reach your UDP port.",
        )
    } else if tcp == Unknown {
        (Unknown, "Testing. It can take a minute and a half.")
    } else {
        (Ok, "All good: others can connect to you.")
    };
    Diagnosis {
        verdict: verdict.into(),
        outcome,
        checks,
        fixes,
    }
}

impl Engine {
    pub async fn diagnosis(&self) -> Diagnosis {
        let cfg = self.cfg().clone();
        let local_ip = match cfg.bind_ip() {
            Some(ip) => Some(ip),
            None => crate::nat::local_ip_towards(Ipv4Addr::new(1, 1, 1, 1)).await,
        };
        let facts = {
            let st = self.state();
            Facts {
                tcp: self.tcp_port,
                udp: self.udp_port,
                server: st.server.as_ref().map(|s| s.high_id),
                kad: cfg.kad,
                kad_connected: st.kad.connected,
                kad_tcp: st.kad.tcp_test,
                kad_udp: st.kad.udp_test,
                upnp: cfg.upnp,
                mapped: st.port_mapped,
                router_ip: st.router_ip,
                public_ip: st.public_ip(),
                local_ip,
                vpn_down: st.vpn_down,
                container: std::path::Path::new("/.dockerenv").exists(),
            }
        };
        diagnose(&facts)
    }

    /// Repeats the tests: the router, Kad's, and the server's, which needs a new login.
    pub fn test_connection(&self) {
        self.upnp_changed.notify_one();
        self.stun_retry.notify_waiters();
        let _ = self.kad_tx.send(crate::kad::Cmd::TestPorts);
        let low = {
            let mut st = self.state();
            (st.kad.tcp_test, st.kad.udp_test) = (None, None);
            match &st.server {
                Some(s) if s.high_id => return,
                Some(s) => s.address.parse().ok(),
                None if st.server_connecting => return,
                None => None,
            }
        };
        self.connect_server(low);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_to_fix() {
        let base = Facts {
            tcp: 4662,
            udp: 4672,
            server: Some(false),
            kad: true,
            kad_connected: true,
            kad_tcp: Some(false),
            kad_udp: Some(false),
            upnp: true,
            mapped: Some(false),
            public_ip: Some(Ipv4Addr::new(80, 1, 2, 3)),
            local_ip: Some(Ipv4Addr::new(192, 168, 1, 5)),
            ..Facts::default()
        };
        let d = diagnose(&base);
        assert_eq!((d.outcome, d.fixes.len()), (Outcome::Bad, 3));
        assert!(d.fixes[1].contains("192.168.1.5"));
        let first = |f: Facts| diagnose(&f).fixes.remove(0);
        let router = |a, b, c, d| Facts {
            mapped: Some(true),
            router_ip: Some(Ipv4Addr::new(a, b, c, d)),
            ..base.clone()
        };
        assert!(first(router(100, 70, 1, 1)).contains("CGNAT"));
        assert!(first(router(192, 168, 0, 2)).contains("bridge"));
        assert!(first(router(80, 9, 9, 9)).contains("VPN"));
        assert!(first(router(80, 1, 2, 3)).contains("antivirus"));
        let docker = Facts {
            container: true,
            ..base.clone()
        };
        assert!(first(docker.clone()).contains("-p 4662:4662"));
        assert!(!diagnose(&docker).fixes[1].contains("192.168.1.5"));

        // One success is enough, whatever the others say.
        let good = Facts {
            server: Some(true),
            kad_tcp: None,
            kad_udp: None,
            ..base.clone()
        };
        let d = diagnose(&good);
        assert_eq!((d.outcome, d.fixes.len()), (Outcome::Ok, 0));
        // Old Kad results mean nothing once Kad is gone.
        let testing = Facts {
            server: None,
            kad_tcp: None,
            kad_udp: None,
            ..base.clone()
        };
        assert_eq!(diagnose(&testing).outcome, Outcome::Unknown);
        let offline = Facts {
            server: None,
            kad_connected: false,
            ..base
        };
        assert_eq!(diagnose(&offline).verdict, "openmule is not connected.");
    }
}
