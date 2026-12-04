//! Кроссплатформенные пути приложения (Linux / Windows).
//!
//! Linux:   ~/.config/butter_soundcloud, ~/.cache/butter_soundcloud, ~/.local/share/butter_soundcloud
//! Windows: %APPDATA%\butter_soundcloud, %LOCALAPPDATA%\butter_soundcloud\cache, %LOCALAPPDATA%\butter_soundcloud

use std::path::PathBuf;

pub const APP_DIR: &str = "butter_soundcloud";

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(windows)]
fn env_dir(var: &str, fallback: &[&str]) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| {
        let mut p = home_dir();
        for part in fallback {
            p.push(part);
        }
        p
    })
}

/// Настройки и небольшие пользовательские данные (config.json, lyrics_cache).
pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    {
        env_dir("APPDATA", &["AppData", "Roaming"]).join(APP_DIR)
    }
    #[cfg(not(windows))]
    {
        home_dir().join(".config").join(APP_DIR)
    }
}

/// Кэш, который можно безопасно удалить (стримы треков).
pub fn cache_dir() -> PathBuf {
    #[cfg(windows)]
    {
        env_dir("LOCALAPPDATA", &["AppData", "Local"]).join(APP_DIR).join("cache")
    }
    #[cfg(not(windows))]
    {
        home_dir().join(".cache").join(APP_DIR)
    }
}

/// Постоянные данные (импортированные треки, whisper).
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        env_dir("LOCALAPPDATA", &["AppData", "Local"]).join(APP_DIR)
    }
    #[cfg(not(windows))]
    {
        home_dir().join(".local").join("share").join(APP_DIR)
    }
}

/// User-Agent, соответствующий текущей ОС (важно для DataDome: cookie привязаны к UA).
pub fn firefox_user_agent(version: &str) -> String {
    #[cfg(windows)]
    {
        format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:{v}) Gecko/20100101 Firefox/{v}", v = version)
    }
    #[cfg(not(windows))]
    {
        format!("Mozilla/5.0 (X11; Linux x86_64; rv:{v}) Gecko/20100101 Firefox/{v}", v = version)
    }
}

pub fn default_user_agent() -> String {
    firefox_user_agent("153.0")
}

/// Открыть URL в браузере по умолчанию.
pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}
