use bytes::Bytes;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use rodio::Source;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedTrackMeta {
    pub duration_ms: Option<u64>,
    pub filename: String,
}

pub struct AudioCache {
    cache_dir: PathBuf,
    imported_dir: PathBuf,
}

#[allow(dead_code)]
impl AudioCache {
    pub fn new() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let cache_dir = PathBuf::from(&home).join(".cache").join("butter_soundcloud").join("tracks");
        let imported_dir = PathBuf::from(&home).join(".local").join("share").join("butter_soundcloud").join("imported");
        let _ = std::fs::create_dir_all(&cache_dir);
        let _ = std::fs::create_dir_all(&imported_dir);
        Self { cache_dir, imported_dir }
    }

    pub fn is_imported(&self, track_id: &str) -> bool {
        self.imported_dir.join(format!("{}.audio", track_id)).exists()
    }

    pub fn get_imported(&self, track_id: &str) -> Option<Bytes> {
        let path = self.imported_dir.join(format!("{}.audio", track_id));
        if path.exists() {
            if let Ok(data) = std::fs::read(&path) {
                if !data.is_empty() {
                    return Some(Bytes::from(data));
                }
            }
        }
        None
    }

    pub fn get_imported_duration(&self, track_id: &str) -> Option<u64> {
        let meta_path = self.imported_dir.join(format!("{}.json", track_id));
        if let Ok(data) = std::fs::read_to_string(&meta_path) {
            if let Ok(mut meta) = serde_json::from_str::<ImportedTrackMeta>(&data) {
                if let Some(dur) = meta.duration_ms {
                    return Some(dur);
                }
                // Fallback: decode .audio file to get accurate duration and cache it
                let audio_path = self.imported_dir.join(format!("{}.audio", track_id));
                if let Ok(audio_bytes) = std::fs::read(&audio_path) {
                    let cursor = std::io::Cursor::new(audio_bytes);
                    if let Ok(decoder) = rodio::Decoder::new(cursor) {
                        let channels = decoder.channels();
                        let sample_rate = decoder.sample_rate();
                        if channels > 0 && sample_rate > 0 {
                            let sample_count = decoder.convert_samples::<f32>().count();
                            let secs = (sample_count as f64) / (channels as f64 * sample_rate as f64);
                            let dur_ms = (secs * 1000.0) as u64;
                            meta.duration_ms = Some(dur_ms);
                            if let Ok(new_json) = serde_json::to_string(&meta) {
                                let _ = std::fs::write(&meta_path, new_json);
                            }
                            return Some(dur_ms);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn save_imported(&self, track_id: &str, bytes: &Bytes, duration_ms: Option<u64>, filename: &str) {
        let _ = std::fs::create_dir_all(&self.imported_dir);
        let audio_path = self.imported_dir.join(format!("{}.audio", track_id));
        let _ = std::fs::write(&audio_path, bytes);

        // Remove any old cached preview snippet to prevent cache conflict
        self.remove_cached(track_id);

        let meta = ImportedTrackMeta {
            duration_ms,
            filename: filename.to_string(),
        };
        if let Ok(json) = serde_json::to_string(&meta) {
            let meta_path = self.imported_dir.join(format!("{}.json", track_id));
            let _ = std::fs::write(&meta_path, json);
        }
    }

    pub fn remove_imported(&self, track_id: &str) {
        let audio_path = self.imported_dir.join(format!("{}.audio", track_id));
        let _ = std::fs::remove_file(audio_path);
        let meta_path = self.imported_dir.join(format!("{}.json", track_id));
        let _ = std::fs::remove_file(meta_path);
    }

    pub fn get_cached(&self, track_id: &str) -> Option<Bytes> {
        if let Some(imported) = self.get_imported(track_id) {
            return Some(imported);
        }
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

    pub fn get_audio_file_path(&self, track_id: &str) -> Option<PathBuf> {
        let imported_path = self.imported_dir.join(format!("{}.audio", track_id));
        if imported_path.exists() {
            return Some(imported_path);
        }
        let cached_path = self.cache_dir.join(format!("{}.mp3", track_id));
        if cached_path.exists() {
            return Some(cached_path);
        }
        None
    }

    pub fn is_cached_short(&self, track_id: &str) -> bool {
        if self.is_imported(track_id) {
            return false;
        }
        let path = self.cache_dir.join(format!("{}.mp3", track_id));
        if let Ok(meta) = std::fs::metadata(&path) {
            // A 30s 128kbps MP3 is around 480KB. If size < 750KB, it's likely a 30s preview snippet.
            return meta.len() < 750_000;
        }
        false
    }

    pub fn remove_cached(&self, track_id: &str) {
        let path = self.cache_dir.join(format!("{}.mp3", track_id));
        let _ = std::fs::remove_file(path);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_imported_duration_fallback() {
        let cache = AudioCache::new();
        if cache.is_imported("2082720039") {
            let dur = cache.get_imported_duration("2082720039");
            println!("Resolved imported duration for 2082720039: {:?}", dur);
            assert!(dur.is_some());
            let ms = dur.unwrap();
            assert!(ms > 35_000, "Duration should be greater than 35s, got {}ms", ms);
        }
    }
}
