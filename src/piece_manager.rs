use crate::torrent::Torrent;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, VecDeque};

const MAX_PENDING_REQUESTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    index: u32,
    hash: [u8; 20],
    length: u64,
    blocks: BTreeMap<u32, Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub piece_index: u32,
    pub offset: u32,
    pub length: u32,
}

pub struct PieceManager {
    torrent: Torrent,
    pieces: Vec<Piece>,
    work_queue: VecDeque<Block>,
    pending_blocks: Vec<Block>,
    downloaded_pieces_count: u32,
    total_blocks: u32,
}

impl PieceManager {
    pub fn new(torrent: Torrent) -> Self {
        let total_blocks = Self::calculate_total_blocks(&torrent);
        let pieces = torrent
            .info
            .pieces
            .chunks_exact(20)
            .enumerate()
            .map(|(i, hash_chunk)| {
                let mut hash = [0; 20];
                hash.copy_from_slice(hash_chunk);
                let length = if i == torrent.info.pieces.len() / 20 - 1 {
                    torrent.total_length % torrent.info.piece_length
                } else {
                    torrent.info.piece_length
                };
                Piece {
                    index: i as u32,
                    hash,
                    length,
                    blocks: BTreeMap::new(),
                }
            })
            .collect();

        let work_queue = Self::create_work_queue(&torrent);

        Self {
            torrent,
            pieces,
            work_queue,
            pending_blocks: Vec::new(),
            downloaded_pieces_count: 0,
            total_blocks,
        }
    }

    fn calculate_total_blocks(torrent: &Torrent) -> u32 {
        let num_pieces = torrent.info.pieces.len() / 20;
        let mut total_blocks = 0;
        for i in 0..num_pieces {
            let piece_length = if i == num_pieces - 1 {
                torrent.total_length % torrent.info.piece_length
            } else {
                torrent.info.piece_length
            };
            total_blocks += (piece_length as f64 / 16384.0).ceil() as u32;
        }
        total_blocks
    }

    fn create_work_queue(torrent: &Torrent) -> VecDeque<Block> {
        let mut work_queue = VecDeque::new();
        let num_pieces = torrent.info.pieces.len() / 20;

        for i in 0..num_pieces {
            let piece_length = if i == num_pieces - 1 {
                torrent.total_length % torrent.info.piece_length
            } else {
                torrent.info.piece_length
            };

            let num_blocks = (piece_length as f64 / 16384.0).ceil() as u32;
            for j in 0..num_blocks {
                let block_length = if j == num_blocks - 1 {
                    let remainder = piece_length as u32 % 16384;
                    if remainder == 0 {
                        16384
                    } else {
                        remainder
                    }
                } else {
                    16384
                };
                work_queue.push_back(Block {
                    piece_index: i as u32,
                    offset: j * 16384,
                    length: block_length,
                });
            }
        }
        work_queue
    }

    pub fn get_work(&mut self, am_choked: bool, peer_pieces: &[bool]) -> Option<Block> {
        if am_choked || self.pending_blocks.len() >= MAX_PENDING_REQUESTS {
            return None;
        }

        for _ in 0..self.work_queue.len() {
            if let Some(block) = self.work_queue.pop_front() {
                if peer_pieces[block.piece_index as usize] {
                    self.pending_blocks.push(block.clone());
                    return Some(block);
                } else {
                    self.work_queue.push_back(block);
                }
            }
        }
        None
    }

    pub fn block_received(&mut self, piece_index: u32, offset: u32, data: Vec<u8>) {
        if let Some(pos) = self
            .pending_blocks
            .iter()
            .position(|b| b.piece_index == piece_index && b.offset == offset)
        {
            self.pending_blocks.remove(pos);
            let piece = &mut self.pieces[piece_index as usize];
            piece.blocks.insert(offset, data);

            let num_blocks_for_piece = (piece.length as f64 / 16384.0).ceil() as usize;
            if piece.blocks.len() == num_blocks_for_piece {
                self.verify_and_save_piece(piece_index);
            }
        }
    }

    fn verify_and_save_piece(&mut self, piece_index: u32) {
        let piece = &mut self.pieces[piece_index as usize];
        let mut piece_data = Vec::new();
        for (_, block_data) in piece.blocks.iter() {
            piece_data.extend_from_slice(block_data);
        }

        let mut hasher = Sha1::new();
        hasher.update(&piece_data);
        let hash: [u8; 20] = hasher.finalize().into();

        if hash == piece.hash {
            self.downloaded_pieces_count += 1;
            println!(
                "Piece {} verified and saved. ({}/{})",
                piece_index,
                self.downloaded_pieces_count,
                self.pieces.len()
            );
        } else {
            println!("Piece {} hash mismatch. Retrying.", piece_index);
            let num_blocks = (piece.length as f64 / 16384.0).ceil() as u32;
            for j in 0..num_blocks {
                let block_length = if j == num_blocks - 1 {
                    let remainder = piece.length as u32 % 16384;
                    if remainder == 0 {
                        16384
                    } else {
                        remainder
                    }
                } else {
                    16384
                };
                self.work_queue.push_front(Block {
                    piece_index,
                    offset: j * 16384,
                    length: block_length,
                });
            }
            piece.blocks.clear();
        }
    }

    pub fn downloaded_blocks_count(&self) -> u32 {
        self.pieces
            .iter()
            .map(|p| p.blocks.len() as u32)
            .sum()
    }

    pub fn total_blocks_count(&self) -> u32 {
        self.total_blocks
    }

    pub fn is_complete(&self) -> bool {
        self.downloaded_pieces_count as usize == self.pieces.len()
    }

    pub fn get_file_bytes(&self) -> Vec<u8> {
        let mut file_bytes = Vec::new();
        let mut all_pieces: BTreeMap<u32, Vec<u8>> = BTreeMap::new();

        for piece in &self.pieces {
            let mut piece_data = Vec::new();
            let mut ordered_blocks = piece.blocks.iter().collect::<Vec<_>>();
            ordered_blocks.sort_by_key(|(&offset, _)| offset);
            for (_, block_data) in ordered_blocks {
                piece_data.extend_from_slice(block_data);
            }
            all_pieces.insert(piece.index, piece_data);
        }

        for i in 0..self.pieces.len() {
            if let Some(piece_data) = all_pieces.get(&(i as u32)) {
                file_bytes.extend_from_slice(piece_data);
            }
        }

        file_bytes
    }
}
