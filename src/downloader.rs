use crate::{
    message::Message,
    piece_manager::{self, PieceManager},
    torrent::Torrent,
};
use anyhow::Result;
use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

pub fn download_file(stream: &mut TcpStream, torrent: &Torrent) -> Result<()> {
    let mut piece_manager = PieceManager::new(torrent.clone());
    let mut peer_pieces = vec![false; torrent.info.pieces.len() / 20];

    stream.set_read_timeout(Some(Duration::from_secs(15)))?;

    let interested_message = Message::Interested.serialize();
    stream.write_all(&interested_message)?;

    let mut am_choked = true;

    loop {
        if piece_manager.is_complete() {
            println!("Download complete!");
            break;
        }

        match Message::read(stream) {
            Ok(message) => {
                match message {
                    Message::Choke => {
                        am_choked = true;
                        println!("Peer choked");
                    }
                    Message::Unchoke => {
                        am_choked = false;
                        println!("Peer unchoked");
                    }
                    Message::Have(piece_index) => {
                        if (piece_index as usize) < peer_pieces.len() {
                            peer_pieces[piece_index as usize] = true;
                        }
                    }
                    Message::Bitfield(bitfield) => {
                        for i in 0..peer_pieces.len() {
                            let byte_index = i / 8;
                            let bit_index = 7 - (i % 8);
                            if (bitfield[byte_index] >> bit_index) & 1 == 1 {
                                peer_pieces[i] = true;
                            }
                        }
                        println!("Received bitfield");
                    }
                    Message::Piece(index, begin, block) => {
                        piece_manager.block_received(index, begin, block);
                        println!(
                            "Progress: {}/{}",
                            piece_manager.downloaded_blocks_count(),
                            piece_manager.total_blocks_count()
                        );
                    }
                    _ => {}
                }
            }
            Err(e) => {
                if let Some(io_err) = e.downcast_ref::<std::io::Error>() {
                    if io_err.kind() != std::io::ErrorKind::WouldBlock {
                        eprintln!("Failed to read message: {}. Disconnecting.", e);
                        break;
                    }
                } else {
                    eprintln!("An unexpected error occurred: {}", e);
                    break;
                }
            }
        }

        if !am_choked {
            while let Some(block) = piece_manager.get_work(am_choked, &peer_pieces) {
                let request_message =
                    Message::Request(block.piece_index, block.offset, block.length).serialize();
                stream.write_all(&request_message)?;
            }
        }
    }

    let file_bytes = piece_manager.get_file_bytes();
    let mut file = std::fs::File::create(&torrent.info.name)?;
    file.write_all(&file_bytes)?;
    println!("File saved to {}", torrent.info.name);

    Ok(())
}
