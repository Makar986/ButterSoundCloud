use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AppLanguage {
    #[default]
    Russian,
    English,
}

impl AppLanguage {
    pub const ALL: [AppLanguage; 2] = [
        AppLanguage::Russian,
        AppLanguage::English,
    ];
}

impl std::fmt::Display for AppLanguage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppLanguage::Russian => write!(f, "Русский"),
            AppLanguage::English => write!(f, "English"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    All,
    Off,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self, lang: AppLanguage) -> &'static str {
        match (self, lang) {
            (RepeatMode::Off, AppLanguage::Russian) => "🔁 Выкл",
            (RepeatMode::Off, AppLanguage::English) => "🔁 Off",
            (RepeatMode::All, AppLanguage::Russian) => "🔁 Все (Очередь)",
            (RepeatMode::All, AppLanguage::English) => "🔁 All (Queue)",
            (RepeatMode::One, AppLanguage::Russian) => "🔂 1 трек",
            (RepeatMode::One, AppLanguage::English) => "🔂 1 Track",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub language: AppLanguage,
    pub user_id: String,
    pub oauth_token: String,
    pub proxy_enabled: bool,
    pub proxy_url: String,
    pub volume: f32,
    pub repeat_mode: RepeatMode,
    pub shuffle_mode: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: AppLanguage::Russian,
            user_id: "1343604030".to_string(),
            oauth_token: String::new(),
            proxy_enabled: false,
            proxy_url: "socks5h://127.0.0.1:12334".to_string(),
            volume: 0.85,
            repeat_mode: RepeatMode::All,
            shuffle_mode: false,
        }
    }
}

impl AppConfig {
    fn config_path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
            .join(".config")
            .join("butter_soundcloud")
            .join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if path.exists() {
            if let Ok(data) = std::fs::read_to_string(&path) {
                if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
                    println!("[CONFIG] Загружены настройки из {:?}", path);
                    return cfg;
                }
            }
        }
        let default = Self::default();
        let _ = default.save();
        default
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())?;
        println!("[CONFIG] Настройки сохранены в {:?}", path);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_config_load_and_save() {
        let cfg = AppConfig::load();
        assert!(!cfg.user_id.is_empty());
        let _ = cfg.save();
        let loaded = AppConfig::load();
        assert_eq!(loaded.user_id, cfg.user_id);
    }
}
