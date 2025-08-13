use crate::{
    peers::{self, Peer},
    torrent::Torrent,
};
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

#[derive(Debug, Deserialize)]
pub struct TrackerResponse {
    pub interval: u64,
    pub peers: serde_bytes::ByteBuf,
}

#[derive(Debug, Serialize)]
struct TrackerRequestParams<'a> {
    #[serde(with = "serde_bytes")]
    info_hash: &'a [u8],
    #[serde(with = "serde_bytes")]
    peer_id: &'a [u8],
    port: u16,
    uploaded: u64,
    downloaded: u64,
    left: u64,
    compact: u8,
}

pub fn get_peers_from_tracker(
    tracker_url: &str,
    torrent: &Torrent,
    peer_id: &[u8; 20],
) -> Result<Vec<Peer>> {
    let client = reqwest::blocking::Client::new();

    let params = TrackerRequestParams {
        info_hash: &torrent.info_hash,
        peer_id,
        port: 6881,
        uploaded: 0,
        downloaded: 0,
        left: torrent.total_length,
        compact: 1,
    };

    let query_string = serde_qs::to_string(&params)?;
    let mut url = url::Url::parse(tracker_url)?;
    url.set_query(Some(&query_string));

    let response = client.get(url).send()?;

    if !response.status().is_success() {
        return Err(anyhow!(
            "Tracker request failed with status: {}. Body: {}",
            response.status(),
            response
                .text()
                .unwrap_or_else(|_| "Could not read body".to_string())
        ));
    }

    let response_bytes = response.bytes()?;
    let tracker_response: TrackerResponse = serde_bencode::from_bytes(&response_bytes)
        .with_context(|| "Failed to deserialize tracker response")?;

    let peers = tracker_response
        .peers
        .chunks_exact(6)
        .map(|chunk| {
            let ip = std::net::Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]).to_string();
            let port = u16::from_be_bytes([chunk[4], chunk[5]]);
            Peer { ip, port }
        })
        .collect();

    Ok(peers)
}

pub fn get_peers_and_handshake(torrent: &Torrent, peer_id: &[u8; 20]) -> Result<Vec<TcpStream>> {
    let tracker_urls = torrent.get_tracker_urls();
    let all_peers = Arc::new(Mutex::new(HashSet::new()));

    let mut successful_streams = Vec::new();

    for tracker_url in tracker_urls {
        match get_peers_from_tracker(&tracker_url, torrent, peer_id) {
            Ok(peers) => {
                let mut new_peers = 0;
                let mut all_peers_lock = all_peers.lock().unwrap();
                for peer in peers {
                    if all_peers_lock.insert(format!("{}:{}", peer.ip, peer.port)) {
                        new_peers += 1;
                        match peers::handshake(&peer, torrent, peer_id) {
                            Ok(stream) => {
                                println!("Handshake successful with peer: {:?}", peer);
                                successful_streams.push(stream);
                            }
                            Err(e) => {
                                eprintln!("Handshake failed with peer {:?}: {}", peer, e);
                            }
                        }
                    }
                }
                if new_peers > 0 {
                    println!(
                        "Discovered {} new peers from tracker: {}",
                        new_peers, tracker_url
                    );
                }
            }
            Err(e) => {
                eprintln!("Failed to get peers from tracker {}: {}", tracker_url, e);
            }
        }
    }

    if successful_streams.len() > 0 {
        return Ok(successful_streams);
    }

    Err(anyhow!("Could not establish handshake with any peer"))
}
