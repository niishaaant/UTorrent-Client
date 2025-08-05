use anyhow::Result;
use std::env;

mod downloader;
mod message;
mod peers;
mod piece_manager;
mod torrent;
mod tracker;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("Usage: {} <torrent-file>", args[0]);
        return Ok(());
    }
    let torrent_file = &args[1];

    let torrent = torrent::Torrent::from_file(torrent_file)?;
    let peer_id = b"-qB4420-987654321012";

    match tracker::get_peers_and_handshake(&torrent, peer_id) {
        Ok(mut stream) => {
            if let Err(e) = downloader::download_file(&mut stream, &torrent) {
                eprintln!("Download failed: {}", e);
            }
        }
        Err(e) => {
            eprintln!("Failed to connect to any peer: {}", e);
        }
    }

    Ok(())
}
