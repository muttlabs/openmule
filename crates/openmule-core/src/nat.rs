//! Router port mapping with UPnP IGD (SSDP discovery + SOAP `AddPortMapping`),
//! or PCP / NAT-PMP when the router has no UPnP ([`crate::pcp`]), so users
//! behind a home router get a High ID without manual forwarding. An IGD2 router also
//! gets IPv6 firewall pinholes for the same ports (`WANIPv6FirewallControl`).

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::time::timeout;

use crate::{Engine, http};

const SERVICES: [&str; 3] = [
    "urn:schemas-upnp-org:service:WANIPConnection:2",
    "urn:schemas-upnp-org:service:WANIPConnection:1",
    "urn:schemas-upnp-org:service:WANPPPConnection:1",
];
const FIREWALL6: &str = "urn:schemas-upnp-org:service:WANIPv6FirewallControl:1";
/// Mappings are renewed well before this lease (seconds) expires.
const LEASE: u32 = 3600;

pub struct Gateway {
    pub control_url: String,
    pub service: &'static str,
    pub local_ip: Ipv4Addr,
    /// Control URL of the IPv6 firewall service, on IGD2 routers.
    pub firewall6: Option<String>,
}

/// Keeps our ports open on the router while the setting is on.
pub async fn map_ports(e: Engine) {
    let mut shutdown = e.shutdown.subscribe();
    let (tcp, udp) = (e.tcp_port, e.udp_port);
    let mut gw: Option<Gateway> = None;
    // The PCP / NAT-PMP gateway, once it mapped our ports.
    let mut pcp_gw: Option<(std::net::SocketAddrV4, Ipv4Addr)> = None;
    let mut pcp_ip = None;
    // IPv6 pinholes: (our address, TCP and UDP pinhole IDs).
    let mut pinholes: Option<(std::net::Ipv6Addr, Vec<String>)> = None;
    loop {
        if !e.cfg().upnp {
            close_ports(gw.take(), pcp_gw.take(), pinholes.take(), tcp, udp).await;
            {
                let mut st = e.state();
                (st.port_mapped, st.router_ip) = (None, None);
            }
            tokio::select! {
                _ = e.upnp_changed.notified() => continue,
                _ = shutdown.changed() => return,
            }
        }
        if gw.is_none() && pcp_gw.is_none() {
            gw = discover().await;
        }
        let ok = match &gw {
            Some(g) => {
                let t = add_mapping(g, "TCP", tcp).await;
                let u = add_mapping(g, "UDP", udp).await;
                match (&t, &u) {
                    (Ok(()), Ok(())) => true,
                    _ => {
                        let err = t.err().or(u.err()).unwrap_or_default();
                        e.log(
                            "warn",
                            format!("UPnP: the router refused the port mapping: {err}"),
                        );
                        false
                    }
                }
            }
            None => match pcp_both(tcp, udp).await {
                Ok((at, local, ip)) => {
                    pcp_gw = Some((at, local));
                    pcp_ip = ip;
                    true
                }
                Err(err) => {
                    if pcp_gw.take().is_some() {
                        e.log(
                            "warn",
                            format!("PCP / NAT-PMP: renewing the port mapping failed: {err}"),
                        );
                    }
                    false
                }
            },
        };
        let router_ip = match &gw {
            Some(g) => external_ip(g).await,
            None => pcp_ip.filter(|_| ok),
        };
        e.state().router_ip = router_ip;
        // Also when a later try succeeds, so a server login done meanwhile is repeated.
        let changed = e.state().port_mapped.replace(ok) != Some(ok);
        if changed {
            match (&gw, ok) {
                (Some(_), true) => {
                    let ext = router_ip
                        .map(|ip| format!(", public IP {ip}"))
                        .unwrap_or_default();
                    e.log(
                        "info",
                        format!("UPnP: mapped TCP {tcp} and UDP {udp} on the router{ext}"),
                    );
                    // A server login done before the mapping still has a Low ID: log in again.
                    if e.state().server.as_ref().is_some_and(|s| !s.high_id) {
                        e.connect_server(
                            e.state()
                                .server
                                .as_ref()
                                .and_then(|s| s.address.parse().ok()),
                        );
                    }
                }
                (None, true) => {
                    let ext = pcp_ip.map(|ip| format!(", public IP {ip}")).unwrap_or_default();
                    e.log(
                        "info",
                        format!("PCP / NAT-PMP: mapped TCP {tcp} and UDP {udp} on the router{ext}"),
                    );
                    if e.state().server.as_ref().is_some_and(|s| !s.high_id) {
                        e.connect_server(
                            e.state()
                                .server
                                .as_ref()
                                .and_then(|s| s.address.parse().ok()),
                        );
                    }
                }
                (None, false) => e.log(
                    "info",
                    "No router with UPnP, PCP or NAT-PMP found; forward the ports manually for a High ID"
                        .into(),
                ),
                _ => {}
            }
        }
        if let Some(g) = &gw {
            pinholes = open_pinholes(&e, g, pinholes.take(), tcp, udp).await;
        }
        if !ok {
            gw = None;
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(if ok { u64::from(LEASE) / 2 } else { 600 })) => {}
            _ = e.upnp_changed.notified() => {}
            _ = shutdown.changed() => {
                return close_ports(gw, pcp_gw, pinholes, tcp, udp).await;
            }
        }
    }
}

/// Removes what [`map_ports`] opened.
async fn close_ports(
    gw: Option<Gateway>,
    pcp_gw: Option<(std::net::SocketAddrV4, Ipv4Addr)>,
    pinholes: Option<(std::net::Ipv6Addr, Vec<String>)>,
    tcp: u16,
    udp: u16,
) {
    if let Some(g) = &gw {
        let _ = soap(g, "DeletePortMapping", &delete_args("TCP", tcp)).await;
        let _ = soap(g, "DeletePortMapping", &delete_args("UDP", udp)).await;
        if let (Some(url), Some((_, ids))) = (&g.firewall6, &pinholes) {
            for id in ids {
                let args = format!("<UniqueID>{id}</UniqueID>");
                let _ = soap_at(url, FIREWALL6, "DeletePinhole", &args).await;
            }
        }
    }
    if let Some((at, local)) = pcp_gw {
        let _ = crate::pcp::map(at, local, true, tcp, 0).await;
        let _ = crate::pcp::map(at, local, false, udp, 0).await;
    }
}

/// Opens (or renews) IPv6 pinholes for both ports to our IPv6 address.
async fn open_pinholes(
    e: &Engine,
    g: &Gateway,
    held: Option<(std::net::Ipv6Addr, Vec<String>)>,
    tcp: u16,
    udp: u16,
) -> Option<(std::net::Ipv6Addr, Vec<String>)> {
    let url = g.firewall6.as_deref()?;
    let ip = {
        let st = e.state();
        st.ipv6.local.filter(|_| st.ipv6.listener)?
    };
    if let Some((held_ip, ids)) = &held
        && *held_ip == ip
    {
        let mut ok = true;
        for id in ids {
            let args = format!("<UniqueID>{id}</UniqueID><NewLeaseTime>{LEASE}</NewLeaseTime>");
            ok &= soap_at(url, FIREWALL6, "UpdatePinhole", &args)
                .await
                .is_ok();
        }
        if ok {
            return held;
        }
    }
    let mut ids = Vec::new();
    for (proto, port) in [(6, tcp), (17, udp)] {
        let args = format!(
            "<RemoteHost></RemoteHost><RemotePort>0</RemotePort><InternalClient>{ip}</InternalClient>\
             <InternalPort>{port}</InternalPort><Protocol>{proto}</Protocol><LeaseTime>{LEASE}</LeaseTime>"
        );
        match soap_at(url, FIREWALL6, "AddPinhole", &args).await {
            Ok(body) => ids.extend(between(&body, "<UniqueID>", "</UniqueID>").map(str::to_owned)),
            Err(err) => {
                tracing::info!("UPnP: the router refused an IPv6 pinhole: {err}");
                return None;
            }
        }
    }
    if held.is_none() {
        e.log(
            "info",
            format!("UPnP: opened the router's IPv6 firewall for TCP {tcp} and UDP {udp}"),
        );
    }
    Some((ip, ids))
}

/// Maps both ports with PCP / NAT-PMP on the default gateway: returns the
/// gateway, our local address and the public IP if the router told it.
async fn pcp_both(
    tcp: u16,
    udp: u16,
) -> Result<(std::net::SocketAddrV4, Ipv4Addr, Option<Ipv4Addr>), String> {
    // No packet is sent: this only asks the OS which interface routes outside.
    let local = local_ip_towards(Ipv4Addr::new(1, 1, 1, 1))
        .await
        .ok_or("no network")?;
    let at =
        std::net::SocketAddrV4::new(crate::pcp::default_gateway(local).await, crate::pcp::PORT);
    let t = crate::pcp::map(at, local, true, tcp, LEASE).await?;
    let u = crate::pcp::map(at, local, false, udp, LEASE).await?;
    if t.external_port != tcp || u.external_port != udp {
        // Peers would be told the wrong port; drop the mapping.
        let _ = crate::pcp::map(at, local, true, tcp, 0).await;
        let _ = crate::pcp::map(at, local, false, udp, 0).await;
        return Err(format!(
            "the router offered other ports ({}/{})",
            t.external_port, u.external_port
        ));
    }
    Ok((at, local, t.external_ip.or(u.external_ip)))
}

pub async fn discover() -> Option<Gateway> {
    let sock = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    for st in [
        "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
        "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
    ] {
        let req = format!(
            "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {st}\r\n\r\n"
        );
        let _ = sock.send_to(req.as_bytes(), "239.255.255.250:1900").await;
    }
    let mut buf = [0u8; 2048];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while let Ok(Ok((n, from))) = timeout(
        deadline - tokio::time::Instant::now(),
        sock.recv_from(&mut buf),
    )
    .await
    {
        let text = String::from_utf8_lossy(&buf[..n]);
        let Some(location) = header(&text, "location") else {
            continue;
        };
        let SocketAddr::V4(from) = from else { continue };
        if let Some(g) = describe(&location, *from.ip()).await {
            return Some(g);
        }
    }
    None
}

fn header(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case(name)
            .then(|| v.trim().to_owned())
    })
}

/// Reads the device description and finds the WAN connection service.
async fn describe(location: &str, router: Ipv4Addr) -> Option<Gateway> {
    let xml = String::from_utf8_lossy(&http::get(location).await.ok()?).into_owned();
    let base = location.split('/').take(3).collect::<Vec<_>>().join("/");
    for service in SERVICES {
        let Some(i) = xml.find(&format!("<serviceType>{service}</serviceType>")) else {
            continue;
        };
        let rest = &xml[i..];
        let end = rest.find("</service>").unwrap_or(rest.len());
        let ctl = between(&rest[..end], "<controlURL>", "</controlURL>")?;
        let firewall6 = xml
            .find(&format!("<serviceType>{FIREWALL6}</serviceType>"))
            .and_then(|i| {
                let rest = &xml[i..];
                let end = rest.find("</service>").unwrap_or(rest.len());
                between(&rest[..end], "<controlURL>", "</controlURL>")
            })
            .map(|ctl| absolute(&base, ctl));
        return Some(Gateway {
            control_url: absolute(&base, ctl),
            service,
            local_ip: local_ip_towards(router).await?,
            firewall6,
        });
    }
    None
}

fn absolute(base: &str, ctl: &str) -> String {
    if ctl.starts_with("http://") {
        ctl.to_owned()
    } else {
        format!("{base}{}{ctl}", if ctl.starts_with('/') { "" } else { "/" })
    }
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(s[i..j].trim())
}

/// The address of the interface that routes to `router`.
pub(crate) async fn local_ip_towards(router: Ipv4Addr) -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    s.connect((router, 1900)).await.ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) => Some(*a.ip()),
        _ => None,
    }
}

fn delete_args(proto: &str, port: u16) -> String {
    format!(
        "<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>{proto}</NewProtocol>"
    )
}

/// Maps `port`, recovering from the usual refusals: a stale mapping of ours (718
/// ConflictInMappingEntry, left by an unclean exit) and routers that only take permanent
/// leases (725 OnlyPermanentLeasesSupported).
async fn add_mapping(g: &Gateway, proto: &str, port: u16) -> Result<(), String> {
    if try_mapping(g, proto, port, LEASE).await.is_ok() {
        return Ok(());
    }
    let _ = soap(g, "DeletePortMapping", &delete_args(proto, port)).await;
    match try_mapping(g, proto, port, LEASE).await {
        Ok(()) => Ok(()),
        Err(_) => try_mapping(g, proto, port, 0).await,
    }
}

async fn try_mapping(g: &Gateway, proto: &str, port: u16, lease: u32) -> Result<(), String> {
    let args = format!(
        "<NewRemoteHost></NewRemoteHost><NewExternalPort>{port}</NewExternalPort><NewProtocol>{proto}</NewProtocol>\
         <NewInternalPort>{port}</NewInternalPort><NewInternalClient>{}</NewInternalClient><NewEnabled>1</NewEnabled>\
         <NewPortMappingDescription>openmule</NewPortMappingDescription><NewLeaseDuration>{lease}</NewLeaseDuration>",
        g.local_ip
    );
    soap(g, "AddPortMapping", &args).await.map(|_| ())
}

pub async fn external_ip(g: &Gateway) -> Option<Ipv4Addr> {
    let body = soap(g, "GetExternalIPAddress", "").await.ok()?;
    between(&body, "<NewExternalIPAddress>", "</NewExternalIPAddress>")?
        .parse()
        .ok()
}

async fn soap(g: &Gateway, action: &str, args: &str) -> Result<String, String> {
    soap_at(&g.control_url, g.service, action, args).await
}

async fn soap_at(url: &str, svc: &str, action: &str, args: &str) -> Result<String, String> {
    let body = format!(
        "<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{svc}\">{args}</u:{action}></s:Body></s:Envelope>"
    );
    let soap_action = format!("\"{svc}#{action}\"");
    let headers = [
        ("Content-Type", "text/xml; charset=\"utf-8\""),
        ("SOAPAction", soap_action.as_str()),
    ];
    http::request("POST", url, &headers, body.as_bytes())
        .await
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .map_err(|e| e.to_string())
}
