use anyhow::{anyhow, Result};
use std::io::Read;
use std::net::TcpStream;

#[derive(Debug)]
pub enum Message {
    KeepAlive,
    Choke,
    Unchoke,
    Interested,
    NotInterested,
    Have(u32),
    Bitfield(Vec<u8>),
    Request(u32, u32, u32),
    Piece(u32, u32, Vec<u8>),
    Cancel(u32, u32, u32),
}

impl Message {
    pub fn serialize(&self) -> Vec<u8> {
        match self {
            Message::KeepAlive => vec![0, 0, 0, 0],
            Message::Choke => vec![0, 0, 0, 1, 0],
            Message::Unchoke => vec![0, 0, 0, 1, 1],
            Message::Interested => vec![0, 0, 0, 1, 2],
            Message::NotInterested => vec![0, 0, 0, 1, 3],
            Message::Have(piece_index) => {
                let mut payload = vec![0, 0, 0, 5, 4];
                payload.extend_from_slice(&piece_index.to_be_bytes());
                payload
            }
            Message::Bitfield(bitfield) => {
                let len = 1 + bitfield.len() as u32;
                let mut payload = Vec::new();
                payload.extend_from_slice(&len.to_be_bytes());
                payload.push(5);
                payload.extend_from_slice(bitfield);
                payload
            }
            Message::Request(index, begin, length) => {
                let mut payload = vec![0, 0, 0, 13, 6];
                payload.extend_from_slice(&index.to_be_bytes());
                payload.extend_from_slice(&begin.to_be_bytes());
                payload.extend_from_slice(&length.to_be_bytes());
                payload
            }
            Message::Piece(index, begin, block) => {
                let len = 9 + block.len() as u32;
                let mut payload = Vec::new();
                payload.extend_from_slice(&len.to_be_bytes());
                payload.push(7);
                payload.extend_from_slice(&index.to_be_bytes());
                payload.extend_from_slice(&begin.to_be_bytes());
                payload.extend_from_slice(block);
                payload
            }
            Message::Cancel(index, begin, length) => {
                let mut payload = vec![0, 0, 0, 13, 8];
                payload.extend_from_slice(&index.to_be_bytes());
                payload.extend_from_slice(&begin.to_be_bytes());
                payload.extend_from_slice(&length.to_be_bytes());
                payload
            }
        }
    }

    pub fn read(stream: &mut TcpStream) -> Result<Self> {
        let mut len_bytes = [0; 4];
        stream.read_exact(&mut len_bytes)?;
        let len = u32::from_be_bytes(len_bytes);

        if len == 0 {
            return Ok(Message::KeepAlive);
        }

        let mut id_byte = [0; 1];
        stream.read_exact(&mut id_byte)?;
        let id = id_byte[0];

        match id {
            0 => Ok(Message::Choke),
            1 => Ok(Message::Unchoke),
            2 => Ok(Message::Interested),
            3 => Ok(Message::NotInterested),
            4 => {
                let mut piece_index_bytes = [0; 4];
                stream.read_exact(&mut piece_index_bytes)?;
                let piece_index = u32::from_be_bytes(piece_index_bytes);
                Ok(Message::Have(piece_index))
            }
            5 => {
                let mut bitfield = vec![0; (len - 1) as usize];
                stream.read_exact(&mut bitfield)?;
                Ok(Message::Bitfield(bitfield))
            }
            6 => {
                let mut index_bytes = [0; 4];
                stream.read_exact(&mut index_bytes)?;
                let index = u32::from_be_bytes(index_bytes);

                let mut begin_bytes = [0; 4];
                stream.read_exact(&mut begin_bytes)?;
                let begin = u32::from_be_bytes(begin_bytes);

                let mut length_bytes = [0; 4];
                stream.read_exact(&mut length_bytes)?;
                let length = u32::from_be_bytes(length_bytes);

                Ok(Message::Request(index, begin, length))
            }
            7 => {
                let mut index_bytes = [0; 4];
                stream.read_exact(&mut index_bytes)?;
                let index = u32::from_be_bytes(index_bytes);

                let mut begin_bytes = [0; 4];
                stream.read_exact(&mut begin_bytes)?;
                let begin = u32::from_be_bytes(begin_bytes);

                let mut block = vec![0; (len - 9) as usize];
                stream.read_exact(&mut block)?;

                Ok(Message::Piece(index, begin, block))
            }
            8 => {
                let mut index_bytes = [0; 4];
                stream.read_exact(&mut index_bytes)?;
                let index = u32::from_be_bytes(index_bytes);

                let mut begin_bytes = [0; 4];
                stream.read_exact(&mut begin_bytes)?;
                let begin = u32::from_be_bytes(begin_bytes);

                let mut length_bytes = [0; 4];
                stream.read_exact(&mut length_bytes)?;
                let length = u32::from_be_bytes(length_bytes);

                Ok(Message::Cancel(index, begin, length))
            }
            _ => Err(anyhow!("Unknown message id: {}", id)),
        }
    }
}