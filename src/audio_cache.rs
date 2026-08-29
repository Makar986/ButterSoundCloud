use bytes::Bytes;
use std::path::PathBuf;

pub struct AudioCache {
    cache_dir: PathBuf,
}

impl AudioCache {
    pub fn new() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let cache_dir = PathBuf::from(home).join(".cache").join("butter_soundcloud").join("tracks");
        let _ = std::fs::create_dir_all(&cache_dir);
        Self { cache_dir }
    }

    pub fn get_cached(&self, track_id: &str) -> Option<Bytes> {
        let path = self.cache_dir.join(format!("{}.mp3", track_id));
        if path.exists() {
            if let Ok(data) = std::fs::read(&path) {
                if !data.is_empty() {
                    return Some(Bytes::from(data));
                }
            }
        }
        None
    }

    pub fn save_to_cache(&self, track_id: &str, bytes: &Bytes) {
        let path = self.cache_dir.join(format!("{}.mp3", track_id));
        let _ = std::fs::write(&path, bytes);
    }

    pub fn get_cache_size_mb(&self) -> f64 {
        let mut total_bytes = 0u64;
        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for entry in entries.filter_map(Result::ok) {
                if let Ok(meta) = entry.metadata() {
                    total_bytes += meta.len();
                }
            }
        }
        (total_bytes as f64) / (1024.0 * 1024.0)
    }

    pub fn clear_cache(&self) {
        if let Ok(entries) = std::fs::read_dir(&self.cache_dir) {
            for entry in entries.filter_map(Result::ok) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}
