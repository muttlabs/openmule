//! Kademlia (Kad 2) node.

use openmule_proto::Md4Hash;
use openmule_proto::msg::SearchQuery;
use serde::Serialize;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

use crate::Engine;

#[derive(Debug, Clone, Default, Serialize)]
pub struct KadStatus {
    pub enabled: bool,
    pub connected: bool,
    pub firewalled: bool,
    pub contacts: usize,
}

#[derive(Debug)]
pub enum Cmd {
    Search(u32, SearchQuery),
    FindSources(Md4Hash, u64),
    Publish,
    Bootstrap(Vec<u8>),
    Save,
}

pub async fn run(e: Engine, _udp: UdpSocket, mut rx: mpsc::UnboundedReceiver<Cmd>) {
    while let Some(c) = rx.recv().await {
        if let Cmd::Search(id, _) = c {
            e.add_results(id, [], true);
        }
    }
}
