use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    pub time_secs: f32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricsVariant {
    pub id: Option<u64>,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: Option<f32>,
    pub is_synced: bool,
    pub lines: Vec<LyricLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricsData {
    pub current_variant_idx: usize,
    pub variants: Vec<LyricsVariant>,
}

impl LyricsData {
    pub fn new(variants: Vec<LyricsVariant>) -> Self {
        Self {
            current_variant_idx: 0,
            variants,
        }
    }

    pub fn current(&self) -> Option<&LyricsVariant> {
        self.variants.get(self.current_variant_idx).or_else(|| self.variants.first())
    }

    pub fn is_synced(&self) -> bool {
        self.current().map_or(false, |v| v.is_synced)
    }

    pub fn lines(&self) -> &[LyricLine] {
        self.current().map_or(&[], |v| &v.lines)
    }

    pub fn title(&self) -> &str {
        self.current().map_or("", |v| &v.title)
    }

    pub fn artist(&self) -> &str {
        self.current().map_or("", |v| &v.artist)
    }

    fn disk_path(track_id: &str) -> std::path::PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        // Очистим track_id от небезопасных символов в имени файла
        let safe_id: String = track_id
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        std::path::PathBuf::from(home)
            .join(".config")
            .join("butter_soundcloud")
            .join("lyrics_cache")
            .join(format!("{}.json", safe_id))
    }

    pub fn save_to_disk(&self, track_id: &str) -> Result<(), String> {
        let path = Self::disk_path(track_id);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())?;
        println!("[LYRICS] Текст сохранен на диск: {:?}", path);
        Ok(())
    }

    pub fn load_from_disk(track_id: &str) -> Option<Self> {
        let path = Self::disk_path(track_id);
        if path.exists() {
            if let Ok(data) = std::fs::read_to_string(&path) {
                if let Ok(lyrics) = serde_json::from_str::<LyricsData>(&data) {
                    println!("[LYRICS] Текст загружен с диска: {:?}", path);
                    return Some(lyrics);
                }
            }
        }
        None
    }

    pub fn delete_from_disk(track_id: &str) {
        let path = Self::disk_path(track_id);
        if path.exists() {
            let _ = std::fs::remove_file(&path);
            println!("[LYRICS] Текст удален с диска: {:?}", path);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LyricsState {
    None,
    Loading { title: String, artist: String },
    Found(LyricsData),
    NotFound { title: String, artist: String, error: String },
}

impl Default for LyricsState {
    fn default() -> Self {
        LyricsState::None
    }
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct LrcLibResponse {
    pub id: Option<u64>,
    pub name: Option<String>,
    #[serde(rename = "trackName")]
    pub track_name: Option<String>,
    #[serde(rename = "artistName")]
    pub artist_name: Option<String>,
    #[serde(rename = "albumName")]
    pub album_name: Option<String>,
    pub duration: Option<f64>,
    pub instrumental: Option<bool>,
    #[serde(rename = "plainLyrics")]
    pub plain_lyrics: Option<String>,
    #[serde(rename = "syncedLyrics")]
    pub synced_lyrics: Option<String>,
}

pub fn clean_title(s: &str) -> String {
    let mut res = s.to_string();
    res = res.replace('–', "-").replace('—', "-");

    let patterns = [
        "(official music video)",
        "[official music video]",
        "(official video)",
        "[official video]",
        "(official audio)",
        "[official audio]",
        "(official track)",
        "[official track]",
        "(music video)",
        "[music video]",
        "(lyric video)",
        "[lyric video]",
        "(lyrics video)",
        "[lyrics video]",
        "(visualizer)",
        "[visualizer]",
        "(lyrics)",
        "[lyrics]",
        "(audio)",
        "[audio]",
        "(remastered)",
        "[remastered]",
        "(hq)",
        "[hq]",
        "(hd)",
        "[hd]",
    ];

    for pattern in patterns {
        let lower = res.to_lowercase();
        if let Some(pos) = lower.find(pattern) {
            res.replace_range(pos..pos + pattern.len(), "");
        }
    }

    res.trim().to_string()
}

pub fn split_artist_title(clean_track: &str) -> Option<(String, String)> {
    if let Some(idx) = clean_track.find(" - ") {
        let artist = clean_track[..idx].trim().to_string();
        let title = clean_track[idx + 3..].trim().to_string();
        if !artist.is_empty() && !title.is_empty() {
            return Some((artist, title));
        }
    }
    None
}

pub fn parse_lrc(content: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut rest = trimmed;
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            if let Some(close_idx) = rest.find(']') {
                let tag = &rest[1..close_idx];
                if let Some(secs) = parse_timestamp(tag) {
                    timestamps.push(secs);
                    rest = rest[close_idx + 1..].trim_start();
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        let text = rest.trim().to_string();
        for t in timestamps {
            lines.push(LyricLine {
                time_secs: t,
                text: text.clone(),
            });
        }
    }

    lines.sort_by(|a, b| a.time_secs.partial_cmp(&b.time_secs).unwrap_or(std::cmp::Ordering::Equal));
    lines
}

fn parse_timestamp(tag: &str) -> Option<f32> {
    let parts: Vec<&str> = tag.split(':').collect();
    if parts.len() == 2 {
        let mins: f32 = parts[0].parse().ok()?;
        let secs: f32 = parts[1].parse().ok()?;
        Some(mins * 60.0 + secs)
    } else {
        None
    }
}

pub fn parse_plain(content: &str) -> Vec<LyricLine> {
    content
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .map(|text| LyricLine {
            time_secs: 0.0,
            text,
        })
        .collect()
}

const LRCLIB_BASE_URL: &str = "https://lrclib.net/api";
const USER_AGENT: &str = "ButterSoundCloud/0.1.0 (https://github.com/makar/BetterDotifyForLinux)";

pub async fn fetch_lyrics(
    raw_title: &str,
    raw_artist: &str,
    duration_secs: Option<f32>,
    proxy_url: Option<String>,
) -> Result<LyricsData, String> {
    let cleaned = clean_title(raw_title);
    let (artist_guess, title_guess) = if let Some((a, t)) = split_artist_title(&cleaned) {
        (a, t)
    } else {
        (raw_artist.to_string(), cleaned.clone())
    };

    println!(
        "[LYRICS] Поиск текста: artist='{}', title='{}' (оригинал: '{}' - '{}')",
        artist_guess, title_guess, raw_artist, raw_title
    );

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(USER_AGENT);

    if let Some(ref p_url) = proxy_url {
        let p_url = p_url.trim();
        if !p_url.is_empty() {
            if let Ok(proxy) = reqwest::Proxy::all(p_url) {
                builder = builder.proxy(proxy);
            }
        }
    }

    let client = builder.build().map_err(|e| e.to_string())?;

    let mut variants: Vec<LyricsVariant> = Vec::new();

    // 1. Попытка через /api/get с отгаданным артистом и названием
    let mut get_params: Vec<(&str, String)> = vec![
        ("artist_name", artist_guess.clone()),
        ("track_name", title_guess.clone()),
    ];
    if let Some(dur) = duration_secs {
        if dur > 5.0 {
            get_params.push(("duration", format!("{:.0}", dur)));
        }
    }

    if let Ok(resp) = client
        .get(format!("{}/get", LRCLIB_BASE_URL))
        .query(&get_params)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(item) = resp.json::<LrcLibResponse>().await {
                if let Some(var) = process_lrc_item_variant(&item, &title_guess, &artist_guess) {
                    variants.push(var);
                }
            }
        }
    }

    // 2. Поиск через /api/search с несколькими запросами для сбора вариантов
    let search_queries = vec![
        format!("{} {}", artist_guess, title_guess),
        if artist_guess != raw_artist {
            format!("{} {}", raw_artist, cleaned)
        } else {
            cleaned.clone()
        },
        title_guess.clone(),
    ];

    for query in search_queries {
        let q = query.trim();
        if q.is_empty() {
            continue;
        }

        if let Ok(resp) = client
            .get(format!("{}/search", LRCLIB_BASE_URL))
            .query(&[("q", q)])
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(items) = resp.json::<Vec<LrcLibResponse>>().await {
                    for it in items {
                        if let Some(var) = process_lrc_item_variant(&it, &title_guess, &artist_guess) {
                            let is_dup = variants.iter().any(|existing| {
                                (var.id.is_some() && existing.id == var.id)
                                    || (existing.lines.len() == var.lines.len()
                                        && existing.title.to_lowercase() == var.title.to_lowercase()
                                        && existing.artist.to_lowercase() == var.artist.to_lowercase())
                            });
                            if !is_dup {
                                variants.push(var);
                            }
                        }
                    }
                }
            }
        }

        if variants.len() >= 6 {
            break;
        }
    }

    if variants.is_empty() {
        return Err("Текст для этого трека не найден".to_string());
    }

    // Синхронизированные варианты первыми
    variants.sort_by(|a, b| b.is_synced.cmp(&a.is_synced));

    Ok(LyricsData::new(variants))
}

pub async fn search_lyrics_variants(
    query: &str,
    proxy_url: Option<String>,
) -> Result<Vec<LyricsVariant>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Пустой поисковый запрос".to_string());
    }

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(USER_AGENT);

    if let Some(ref p_url) = proxy_url {
        let p_url = p_url.trim();
        if !p_url.is_empty() {
            if let Ok(proxy) = reqwest::Proxy::all(p_url) {
                builder = builder.proxy(proxy);
            }
        }
    }

    let client = builder.build().map_err(|e| e.to_string())?;

    let resp = client
        .get(format!("{}/search", LRCLIB_BASE_URL))
        .query(&[("q", q)])
        .send()
        .await
        .map_err(|e| format!("Ошибка сети: {}", e))?;

    if resp.status().is_success() {
        let items: Vec<LrcLibResponse> = resp.json().await.map_err(|e| format!("Ошибка парсинга: {}", e))?;
        let mut results = Vec::new();
        for it in items {
            if let Some(var) = process_lrc_item_variant(&it, "Неизвестный трек", "") {
                let is_dup = results.iter().any(|existing: &LyricsVariant| {
                    (var.id.is_some() && existing.id == var.id)
                        || (existing.lines.len() == var.lines.len()
                            && existing.title.to_lowercase() == var.title.to_lowercase()
                            && existing.artist.to_lowercase() == var.artist.to_lowercase())
                });
                if !is_dup {
                    results.push(var);
                }
            }
        }
        if results.is_empty() {
            return Err("Ничего не найдено по этому запросу".to_string());
        }
        results.sort_by(|a, b| b.is_synced.cmp(&a.is_synced));
        Ok(results)
    } else {
        Err(format!("Ошибка сервера LRCLIB: {}", resp.status()))
    }
}

pub fn parse_imported_lyrics(content: &str, file_name: &str) -> Result<LyricsVariant, String> {
    let synced = parse_lrc(content);
    let (lines, is_synced) = if synced.iter().any(|l| l.time_secs > 0.0) {
        (synced, true)
    } else {
        let plain = parse_plain(content);
        if plain.is_empty() {
            return Err("Файл пуст или не содержит текста".to_string());
        }
        (plain, false)
    };

    Ok(LyricsVariant {
        id: None,
        title: file_name.to_string(),
        artist: "Файл с диска".to_string(),
        album: None,
        duration_secs: None,
        is_synced,
        lines,
    })
}

pub fn process_lrc_item_variant(item: &LrcLibResponse, fallback_title: &str, fallback_artist: &str) -> Option<LyricsVariant> {
    let title = item.track_name.as_deref().unwrap_or(fallback_title).to_string();
    let artist = item.artist_name.as_deref().unwrap_or(fallback_artist).to_string();
    let album = item.album_name.clone();
    let duration_secs = item.duration.map(|d| d as f32);

    if let Some(ref synced) = item.synced_lyrics {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Some(LyricsVariant {
                id: item.id,
                title,
                artist,
                album,
                duration_secs,
                is_synced: true,
                lines,
            });
        }
    }

    if item.instrumental == Some(true) {
        return Some(LyricsVariant {
            id: item.id,
            title,
            artist,
            album,
            duration_secs,
            is_synced: false,
            lines: vec![LyricLine {
                time_secs: 0.0,
                text: "🎶 Инструментальный трек (без слов)".to_string(),
            }],
        });
    }

    if let Some(ref plain) = item.plain_lyrics {
        let lines = parse_plain(plain);
        if !lines.is_empty() {
            return Some(LyricsVariant {
                id: item.id,
                title,
                artist,
                album,
                duration_secs,
                is_synced: false,
                lines,
            });
        }
    }

    None
}

pub fn get_whisper_bin_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::path::PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("butter_soundcloud")
        .join("whisper")
        .join("whisper-cli")
}

pub fn get_whisper_model_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    std::path::PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("butter_soundcloud")
        .join("whisper")
        .join("ggml-tiny.bin")
}

pub async fn generate_ai_lyrics(
    audio_path: std::path::PathBuf,
    track_title: String,
    track_artist: String,
) -> Result<LyricsVariant, String> {
    let whisper_bin = get_whisper_bin_path();
    let model_path = get_whisper_model_path();

    if !whisper_bin.exists() {
        return Err("Исполняемый файл whisper-cli не найден. Установите его или обновите приложение.".to_string());
    }

    // Если модель ещё не скачана, скачиваем её с Hugging Face
    if !model_path.exists() {
        println!("[AI LYRICS] Модель ggml-tiny.bin не найдена, загрузка с Hugging Face...");
        if let Some(parent) = model_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let resp = reqwest::get("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin")
            .await
            .map_err(|e| format!("Не удалось загрузить AI-модель: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("Ошибка сервера при загрузке модели: {}", resp.status()));
        }

        let bytes = resp.bytes().await.map_err(|e| format!("Ошибка чтения модели: {}", e))?;
        std::fs::write(&model_path, &bytes).map_err(|e| format!("Ошибка сохранения модели: {}", e))?;
        println!("[AI LYRICS] Модель ggml-tiny.bin успешно загружена ({} байт)", bytes.len());
    }

    let temp_out_base = std::env::temp_dir().join(format!("ai_lyrics_{}", uuid::Uuid::new_v4()));
    let out_lrc = temp_out_base.with_extension("lrc");
    let whisper_dir = whisper_bin.parent().unwrap_or(std::path::Path::new("."));

    println!("[AI LYRICS] Запуск локального распознавания Whisper на {:?}", audio_path);

    let output = tokio::process::Command::new(&whisper_bin)
        .env("LD_LIBRARY_PATH", whisper_dir)
        .arg("-m")
        .arg(&model_path)
        .arg("-f")
        .arg(&audio_path)
        .arg("-l")
        .arg("auto")
        .arg("-olrc")
        .arg("-of")
        .arg(&temp_out_base)
        .output()
        .await
        .map_err(|e| format!("Ошибка запуска процесса whisper: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Whisper завершился с ошибкой: {}", stderr));
    }

    if !out_lrc.exists() {
        return Err("Whisper не сгенерировал файл текста LRC".to_string());
    }

    let lrc_content = std::fs::read_to_string(&out_lrc)
        .map_err(|e| format!("Не удалось прочитать сгенерированный LRC: {}", e))?;

    let _ = std::fs::remove_file(&out_lrc);

    let mut lines = parse_lrc(&lrc_content);
    if lines.is_empty() {
        let plain = parse_plain(&lrc_content);
        if plain.is_empty() {
            return Err("ИИ не смог распознать разборчивую речь в этом треке".to_string());
        }
        lines = plain;
    }

    let is_synced = lines.iter().any(|l| l.time_secs > 0.0);

    Ok(LyricsVariant {
        id: None,
        title: format!("{} (ИИ Whisper)", track_title),
        artist: track_artist,
        album: Some("Локальный ИИ".to_string()),
        duration_secs: None,
        is_synced,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clean_title() {
        assert_eq!(clean_title("Linkin Park - Numb (Official Video)"), "Linkin Park - Numb");
        assert_eq!(clean_title("Queen – Bohemian Rhapsody [Remastered]"), "Queen - Bohemian Rhapsody");
        assert_eq!(clean_title("PHARAOH — Дико, например (Lyrics Video)"), "PHARAOH - Дико, например");
        assert_eq!(clean_title("Song Name [HQ]"), "Song Name");
    }

    #[test]
    fn test_split_artist_title() {
        let (artist, title) = split_artist_title("Eminem - Without Me").unwrap();
        assert_eq!(artist, "Eminem");
        assert_eq!(title, "Without Me");

        assert!(split_artist_title("Just Track Name").is_none());
    }

    #[test]
    fn test_parse_lrc() {
        let lrc = r#"
[ti:Numb]
[ar:Linkin Park]
[00:21.58]I'm tired of being what you want me to be
[00:25.62]Feeling so faithless, lost under the surface
[00:30.00]
"#;
        let lines = parse_lrc(lrc);
        assert_eq!(lines.len(), 3);
        assert!((lines[0].time_secs - 21.58).abs() < 0.01);
        assert_eq!(lines[0].text, "I'm tired of being what you want me to be");
        assert!((lines[1].time_secs - 25.62).abs() < 0.01);
        assert_eq!(lines[1].text, "Feeling so faithless, lost under the surface");
        assert!((lines[2].time_secs - 30.00).abs() < 0.01);
        assert_eq!(lines[2].text, "");
    }

    #[test]
    fn test_parse_plain() {
        let plain = "First line\nSecond line\n\nThird line";
        let lines = parse_plain(plain);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "First line");
        assert_eq!(lines[1].text, "Second line");
        assert_eq!(lines[2].text, "Third line");
    }

    #[test]
    fn test_lyrics_persistence() {
        let test_track_id = "test_track_12345";
        let variant = LyricsVariant {
            id: Some(999),
            title: "Test Song".to_string(),
            artist: "Test Artist".to_string(),
            album: Some("Test Album".to_string()),
            duration_secs: Some(180.0),
            is_synced: true,
            lines: vec![LyricLine {
                time_secs: 10.5,
                text: "Hello World".to_string(),
            }],
        };
        let mut data = LyricsData::new(vec![variant]);
        data.current_variant_idx = 0;

        // Save
        assert!(data.save_to_disk(test_track_id).is_ok());

        // Load
        let loaded = LyricsData::load_from_disk(test_track_id);
        assert!(loaded.is_some());
        let loaded_data = loaded.unwrap();
        assert_eq!(loaded_data.current_variant_idx, 0);
        assert_eq!(loaded_data.title(), "Test Song");
        assert_eq!(loaded_data.lines().len(), 1);
        assert_eq!(loaded_data.lines()[0].text, "Hello World");

        // Cleanup
        LyricsData::delete_from_disk(test_track_id);
        assert!(LyricsData::load_from_disk(test_track_id).is_none());
    }
}
