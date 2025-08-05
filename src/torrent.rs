use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::fs;

#[derive(Debug, Deserialize, Clone)]
pub struct Torrent {
    pub announce: String,
    #[serde(rename = "announce-list")]
    pub announce_list: Option<Vec<Vec<String>>>,
    pub info: Info,
    #[serde(skip)]
    pub info_hash: [u8; 20],
    #[serde(skip)]
    pub total_length: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Info {
    pub name: String,
    #[serde(rename = "piece length")]
    pub piece_length: u64,
    pub pieces: serde_bytes::ByteBuf,
    #[serde(flatten)]
    pub file_info: FileInfo,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum FileInfo {
    Single { length: u64 },
    Multi { files: Vec<File> },
}

#[derive(Debug, Deserialize, Clone)]
pub struct File {
    pub length: u64,
    pub path: Vec<String>,
}

impl Torrent {
    pub fn from_file(file_path: &str) -> Result<Self> {
        let torrent_bytes = fs::read(file_path)
            .with_context(|| format!("Failed to read torrent file: {}", file_path))?;

        let bencode_value: serde_bencode::value::Value = serde_bencode::from_bytes(&torrent_bytes)
            .with_context(|| "Failed to parse bencoded torrent file")?;

        let info_bencode =
            if let serde_bencode::value::Value::Dict(mut dict) = bencode_value.clone() {
                if let Some(info) = dict.remove(&b"info".to_vec()) {
                    serde_bencode::to_bytes(&info)
                        .with_context(|| "Failed to extract 'info' dictionary to bytes")?
                } else {
                    return Err(anyhow!("'info' key not found in torrent file"));
                }
            } else {
                return Err(anyhow!("Torrent file is not a dictionary"));
            };

        let mut hasher = Sha1::new();
        hasher.update(&info_bencode);
        let info_hash: [u8; 20] = hasher.finalize().into();

        let mut torrent: Torrent = serde_bencode::from_bytes(&torrent_bytes)
            .with_context(|| "Failed to deserialize torrent file")?;

        torrent.info_hash = info_hash;

        torrent.total_length = match &torrent.info.file_info {
            FileInfo::Single { length } => *length,
            FileInfo::Multi { files } => files.iter().map(|f| f.length).sum(),
        };

        Ok(torrent)
    }

    pub fn get_tracker_urls(&self) -> Vec<String> {
        let mut trackers = HashSet::new();
        trackers.insert(self.announce.clone());

        if let Some(announce_list) = &self.announce_list {
            for tier in announce_list {
                for tracker_url in tier {
                    trackers.insert(tracker_url.clone());
                }
            }
        }

        trackers
            .into_iter()
            .filter(|url| url.starts_with("http"))
            .collect()
    }
}
