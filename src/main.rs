use anyhow::Result;
use rand::{distr::StandardUniform, Rng};
use std::env;

mod downloader;
mod message;
mod peers;
mod piece_manager;
mod torrent;
mod tracker;

fn generate_peer_id() -> [u8; 20] {
    let prefix = b"-qB4420-";
    let mut peer_id = [0u8; 20];
    peer_id[..prefix.len()].copy_from_slice(prefix);
    let mut rng = rand::rng();
    for i in prefix.len()..20 {
        peer_id[i] = b'0' + (rng.random_range(0..10) as u8);
    }
    peer_id
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("No torrent file found, usage: cargo run <torrent-file>");
        return Ok(());
    }
    let torrent_file = &args[1];

    let torrent = torrent::Torrent::from_file(torrent_file)?;
    let peer_id = &generate_peer_id();

    match tracker::get_peers_and_handshake(&torrent, peer_id) {
        Ok(streams) => {
            for mut stream in streams {
                if let Err(e) = downloader::download_file(&mut stream, &torrent) {
                    eprintln!("Download failed: {}", e);
                }
            }
        }
        Err(e) => {
            eprintln!("Failed to connect to any peer: {}", e);
        }
    }

    Ok(())
}
