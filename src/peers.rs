use crate::torrent::Torrent;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Peer {
    pub ip: String,
    pub port: u16,
}

impl Peer {
    pub fn address(&self) -> Result<SocketAddr> {
        let addr_str = format!("{}:{}", self.ip, self.port);
        let socket_addr: SocketAddr = addr_str.parse()?;
        Ok(socket_addr)
    }
}

#[derive(Debug)]
pub struct Handshake {
    pub pstrlen: u8,
    pub pstr: String,
    pub reserved: [u8; 8],
    pub info_hash: [u8; 20],
    pub peer_id: [u8; 20],
}

impl Handshake {
    pub fn new(info_hash: [u8; 20], peer_id: &[u8; 20]) -> Self {
        let mut peer_id_bytes = [0u8; 20];
        peer_id_bytes.copy_from_slice(peer_id);

        Self {
            pstrlen: 19,
            pstr: "BitTorrent protocol".to_string(),
            reserved: [0; 8],
            info_hash,
            peer_id: peer_id_bytes,
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(68);
        bytes.push(self.pstrlen);
        bytes.extend_from_slice(self.pstr.as_bytes());
        bytes.extend_from_slice(&self.reserved);
        bytes.extend_from_slice(&self.info_hash);
        bytes.extend_from_slice(&self.peer_id);
        bytes
    }

    pub fn read_from(stream: &mut TcpStream) -> Result<Self> {
        let mut pstrlen_buf = [0u8; 1];
        stream.read_exact(&mut pstrlen_buf)?;
        let pstrlen = pstrlen_buf[0];

        if pstrlen != 19 {
            return Err(anyhow!(
                "Invalid pstrlen: expected 19, got {}",
                pstrlen
            ));
        }

        let mut pstr_buf = vec![0u8; pstrlen as usize];
        stream.read_exact(&mut pstr_buf)?;
        let pstr = String::from_utf8(pstr_buf)?;

        if pstr != "BitTorrent protocol" {
            return Err(anyhow!(
                "Invalid pstr: expected 'BitTorrent protocol', got '{}'",
                pstr
            ));
        }

        let mut reserved_buf = [0u8; 8];
        stream.read_exact(&mut reserved_buf)?;

        let mut info_hash_buf = [0u8; 20];
        stream.read_exact(&mut info_hash_buf)?;

        let mut peer_id_buf = [0u8; 20];
        stream.read_exact(&mut peer_id_buf)?;

        Ok(Self {
            pstrlen,
            pstr,
            reserved: reserved_buf,
            info_hash: info_hash_buf,
            peer_id: peer_id_buf,
        })
    }
}

pub fn handshake(peer: &Peer, torrent: &Torrent, peer_id: &[u8; 20]) -> Result<TcpStream> {
    let peer_addr = peer.address()?;
    let mut stream = TcpStream::connect_timeout(&peer_addr, Duration::from_secs(3))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    let handshake = Handshake::new(torrent.info_hash, peer_id);
    let handshake_bytes = handshake.serialize();

    stream.write_all(&handshake_bytes)?;

    let received_handshake = Handshake::read_from(&mut stream)?;

    if received_handshake.info_hash != torrent.info_hash {
        return Err(anyhow!("Info hash mismatch"));
    }

    Ok(stream)
}