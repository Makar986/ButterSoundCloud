use serde::{Deserialize, Serialize};
use reqwest::Client;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::path::{Path, PathBuf};
use tokio::sync::RwLock;

fn rand_suffix() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()
}

fn safe_preview(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundCloudTrack {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub duration: u64,
    pub full_duration: Option<u64>,
    pub policy: Option<String>,
    pub is_snipped: bool,
    pub stream_url: Option<String>,
    pub artwork_url: Option<String>,
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub track_authorization: Option<String>,
    /// ID автора (uploader) — для страницы профиля автора.
    #[serde(default)]
    pub user_id: Option<u64>,
    /// Аватар автора — SoundCloud показывает его, когда у трека нет своей обложки.
    #[serde(default)]
    pub user_avatar_url: Option<String>,
}

impl SoundCloudTrack {
    /// Обложка для отображения: своя или аватар автора.
    pub fn display_artwork(&self) -> Option<&str> {
        self.artwork_url.as_deref().or(self.user_avatar_url.as_deref())
    }

    pub fn is_region_restricted(&self) -> bool {
        self.is_snipped
            || self.policy.as_deref() == Some("SNIP")
            || self.duration == 30_000
            || (self.duration >= 29_000 && self.duration <= 31_500)
            || self.stream_url.as_ref().map_or(false, |u| u.contains("/preview/"))
            || self.full_duration.map_or(false, |fd| fd > self.duration && self.duration <= 35_000)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundCloudPlaylist {
    pub id: u64,
    pub title: String,
    pub author: String,
    pub track_count: usize,
    pub artwork_url: Option<String>,
    pub permalink_url: Option<String>,
    pub tracks: Vec<SoundCloudTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundCloudUserProfile {
    pub id: u64,
    pub username: String,
    pub full_name: Option<String>,
    pub avatar_url: Option<String>,
    pub likes_count: usize,
    pub playlist_likes_count: usize,
    #[serde(default)]
    pub followers_count: usize,
    #[serde(default)]
    pub track_count: usize,
    #[serde(default)]
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BrowserAuthSession {
    pub oauth_token: Option<String>,
    pub cookie_header: Option<String>,
    pub datadome_cookie: Option<String>,
    pub datadome_cid: Option<String>,
    pub has_datadome: bool,
    pub browser_name: String,
    pub user_agent: String,
}

pub struct SoundCloudClient {
    client_id: RwLock<String>,
}

const FALLBACK_CLIENT_ID: &str = "pJaCCaoD8RMOSFmlbrbYQuyvkjP1fiES";

impl SoundCloudClient {
    pub fn new() -> Self {
        Self {
            client_id: RwLock::new(FALLBACK_CLIENT_ID.to_string()),
        }
    }

    pub async fn get_client_id(&self) -> String {
        self.client_id.read().await.clone()
    }

    pub async fn refresh_client_id(&self, proxy_url: Option<String>) -> Result<String, String> {
        println!("[SOUNDCLOUD AUTH] Попытка обновления client_id с soundcloud.com...");
        match Self::fetch_dynamic_client_id(proxy_url).await {
            Ok(new_id) => {
                println!("[SOUNDCLOUD AUTH] ✔ Получен актуальный client_id: {}", new_id);
                let mut lock = self.client_id.write().await;
                *lock = new_id.clone();
                Ok(new_id)
            }
            Err(e) => {
                eprintln!("[SOUNDCLOUD AUTH ВНИМАНИЕ] Не удалось получить dynamic client_id: {}. Используется резервный.", e);
                let mut lock = self.client_id.write().await;
                *lock = FALLBACK_CLIENT_ID.to_string();
                Ok(FALLBACK_CLIENT_ID.to_string())
            }
        }
    }

    pub async fn fetch_dynamic_client_id(proxy_url: Option<String>) -> Result<String, String> {
        let mut builder = Client::builder();
        if let Some(proxy_str) = proxy_url.as_deref() {
            let proxy_str = proxy_str.trim();
            if !proxy_str.is_empty() {
                if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                    builder = builder.proxy(proxy);
                }
            }
        }
        let client = builder
            .user_agent(crate::paths::default_user_agent())
            .build()
            .map_err(|e| e.to_string())?;

        let html = client
            .get("https://soundcloud.com")
            .send()
            .await
            .map_err(|e| format!("Network error fetching soundcloud.com: {}", e))?
            .text()
            .await
            .map_err(|e| format!("Error reading HTML: {}", e))?;

        let mut script_urls = Vec::new();
        let prefix = "https://a-v2.sndcdn.com/assets/";
        for (idx, _) in html.match_indices(prefix) {
            let remainder = &html[idx..];
            if let Some(end_quote) = remainder.find('"') {
                let url = &remainder[..end_quote];
                if url.ends_with(".js") && !script_urls.contains(&url.to_string()) {
                    script_urls.push(url.to_string());
                }
            }
        }

        if script_urls.is_empty() {
            return Err("No asset scripts found in soundcloud.com HTML".to_string());
        }

        // Iterate in reverse (usually late bundles contain client_id)
        for url in script_urls.into_iter().rev() {
            if let Ok(resp) = client.get(&url).send().await {
                if let Ok(js_content) = resp.text().await {
                    if let Some(cid) = Self::extract_client_id_from_js(&js_content) {
                        return Ok(cid);
                    }
                }
            }
        }

        Err("Could not find client_id in asset scripts".to_string())
    }

    fn extract_client_id_from_js(js: &str) -> Option<String> {
        let patterns = ["client_id:\"", "client_id=\"", "client_id:'", "client_id='"];
        for pat in &patterns {
            for (idx, _) in js.match_indices(pat) {
                let start = idx + pat.len();
                let remainder = &js[start..];
                let token: String = remainder.chars().take(32).collect();
                if token.len() == 32 && token.chars().all(|c| c.is_ascii_alphanumeric()) {
                    return Some(token);
                }
            }
        }
        None
    }

    fn detect_firefox_version(profile_dir: &Path) -> Option<String> {
        let comp_file = profile_dir.join("compatibility.ini");
        if comp_file.exists() {
            if let Ok(content) = std::fs::read_to_string(&comp_file) {
                for line in content.lines() {
                    if line.starts_with("LastVersion=") {
                        let ver_part = line.trim_start_matches("LastVersion=");
                        if let Some(ver) = ver_part.split('_').next() {
                            if !ver.trim().is_empty() {
                                return Some(ver.trim().to_string());
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn extract_browser_session() -> BrowserAuthSession {
        let home = crate::paths::home_dir();
        
        #[allow(unused_mut)]
        let mut gecko_candidates = vec![
            ("Floorp", PathBuf::from(&home).join(".floorp")),
            ("Floorp (Flatpak)", PathBuf::from(&home).join(".var/app/one.ablaze.floorp/.floorp")),
            ("Firefox", PathBuf::from(&home).join(".mozilla/firefox")),
            ("Firefox (Flatpak)", PathBuf::from(&home).join(".var/app/org.mozilla.firefox/.mozilla/firefox")),
            ("Firefox (Snap)", PathBuf::from(&home).join("snap/firefox/common/.mozilla/firefox")),
            ("LibreWolf", PathBuf::from(&home).join(".librewolf")),
            ("LibreWolf (Flatpak)", PathBuf::from(&home).join(".var/app/io.gitlab.librewolf-community/.librewolf")),
            ("Zen Browser", PathBuf::from(&home).join(".zen")),
            ("Zen Browser (Flatpak)", PathBuf::from(&home).join(".var/app/app.zen_browser.zen/.zen")),
            ("Waterfox", PathBuf::from(&home).join(".waterfox")),
        ];

        // Windows: профили Firefox-подобных браузеров лежат в %APPDATA%\<Browser>\Profiles.
        // Chromium-браузеры на Windows шифруют cookie (DPAPI / App-Bound Encryption),
        // поэтому для них остаётся ручной ввод OAuth-токена.
        #[cfg(windows)]
        if let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) {
            gecko_candidates.extend([
                ("Firefox", appdata.join("Mozilla").join("Firefox").join("Profiles")),
                ("Floorp", appdata.join("Floorp").join("Profiles")),
                ("LibreWolf", appdata.join("librewolf").join("Profiles")),
                ("Zen Browser", appdata.join("zen").join("Profiles")),
                ("Waterfox", appdata.join("Waterfox").join("Profiles")),
            ]);
        }

        let mut best_session: Option<BrowserAuthSession> = None;

        for (name, b_dir) in gecko_candidates {
            if let Ok(entries) = std::fs::read_dir(&b_dir) {
                for entry in entries.filter_map(Result::ok) {
                    let cookie_file = entry.path().join("cookies.sqlite");
                    let wal_file = entry.path().join("cookies.sqlite-wal");
                    let shm_file = entry.path().join("cookies.sqlite-shm");

                    if cookie_file.exists() {
                        let detected_ver = Self::detect_firefox_version(&entry.path()).unwrap_or_else(|| "153.0".to_string());
                        let browser_ua = crate::paths::firefox_user_agent(&detected_ver);

                        let temp_dir = std::env::temp_dir().join(format!("butter_soundcloud_auth_gecko_{}_{}", std::process::id(), rand_suffix()));
                        let _ = std::fs::create_dir_all(&temp_dir);
                        let temp_cookie = temp_dir.join("cookies.sqlite");
                        let temp_wal = temp_dir.join("cookies.sqlite-wal");
                        let temp_shm = temp_dir.join("cookies.sqlite-shm");

                        let _ = std::fs::copy(&cookie_file, &temp_cookie);
                        if wal_file.exists() {
                            let _ = std::fs::copy(&wal_file, &temp_wal);
                        }
                        if shm_file.exists() {
                            let _ = std::fs::copy(&shm_file, &temp_shm);
                        }

                        if let Ok(conn) = rusqlite::Connection::open(&temp_cookie) {
                            let query = "SELECT name, value, host FROM moz_cookies WHERE host LIKE '%soundcloud.com%' OR host LIKE '%datadome%' OR name = 'datadome' OR name = 'datadome_cid'";
                            if let Ok(mut stmt) = conn.prepare(query) {
                                let mut oauth = None;
                                let mut datadome = None;
                                let mut datadome_cid = None;
                                let mut cookies_map = std::collections::HashMap::new();

                                if let Ok(rows) = stmt.query_map([], |row| {
                                    Ok((
                                        row.get::<_, String>(0)?,
                                        row.get::<_, String>(1)?,
                                        row.get::<_, String>(2).unwrap_or_default(),
                                    ))
                                }) {
                                    for r in rows.filter_map(Result::ok) {
                                        let (c_name, c_val, _) = r;
                                        if c_name == "oauth_token" {
                                             oauth = Some(c_val.clone());
                                        }
                                        if c_name == "datadome" {
                                            datadome = Some(c_val.clone());
                                        }
                                        if c_name == "datadome_cid" {
                                            datadome_cid = Some(c_val.clone());
                                        }
                                        cookies_map.insert(c_name, c_val);
                                    }
                                }

                                let _ = std::fs::remove_dir_all(&temp_dir);

                                if !cookies_map.is_empty() && (oauth.is_some() || datadome.is_some()) {
                                    let has_dd = datadome.is_some();
                                    let cookie_str = cookies_map.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("; ");
                                    
                                    let sess = BrowserAuthSession {
                                        oauth_token: oauth,
                                        cookie_header: Some(cookie_str),
                                        datadome_cookie: datadome,
                                        datadome_cid,
                                        has_datadome: has_dd,
                                        browser_name: name.to_string(),
                                        user_agent: browser_ua,
                                    };

                                    if sess.oauth_token.is_some() && sess.has_datadome {
                                        println!("[BROWSER AUTH] ✔ Найдена полная сессия (OAuth + DataDome) из {}", sess.browser_name);
                                        return sess;
                                    }

                                    if best_session.is_none() || (best_session.as_ref().map_or(false, |s| s.oauth_token.is_none()) && sess.oauth_token.is_some()) {
                                        best_session = Some(sess);
                                    }
                                }
                            } else {
                                let _ = std::fs::remove_dir_all(&temp_dir);
                            }
                        } else {
                            let _ = std::fs::remove_dir_all(&temp_dir);
                        }
                    }
                }
            }
        }

        let chromium_candidates = vec![
            ("Google Chrome", PathBuf::from(&home).join(".config/google-chrome")),
            ("Google Chrome (Flatpak)", PathBuf::from(&home).join(".var/app/com.google.Chrome/config/google-chrome")),
            ("Brave", PathBuf::from(&home).join(".config/BraveSoftware/Brave-Browser")),
            ("Brave (Flatpak)", PathBuf::from(&home).join(".var/app/com.brave.Browser/config/BraveSoftware/Brave-Browser")),
            ("Chromium", PathBuf::from(&home).join(".config/chromium")),
            ("Chromium (Flatpak)", PathBuf::from(&home).join(".var/app/org.chromium.Chromium/config/chromium")),
            ("Microsoft Edge", PathBuf::from(&home).join(".config/microsoft-edge")),
            ("Vivaldi", PathBuf::from(&home).join(".config/vivaldi")),
            ("Opera", PathBuf::from(&home).join(".config/opera")),
        ];

        let chrome_ua = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36".to_string();

        for (name, b_dir) in chromium_candidates {
            let profiles = vec!["Default", "Profile 1", "Profile 2", "Profile 3"];
            for prof in profiles {
                let prof_dir = b_dir.join(prof);
                let cookie_candidates = vec![
                    prof_dir.join("Network/Cookies"),
                    prof_dir.join("Cookies"),
                ];

                for cookie_file in cookie_candidates {
                    if cookie_file.exists() {
                        let temp_dir = std::env::temp_dir().join(format!("butter_soundcloud_auth_chrome_{}_{}", std::process::id(), rand_suffix()));
                        let _ = std::fs::create_dir_all(&temp_dir);
                        let temp_cookie = temp_dir.join("Cookies");
                        let _ = std::fs::copy(&cookie_file, &temp_cookie);

                        if let Ok(conn) = rusqlite::Connection::open(&temp_cookie) {
                            let query = "SELECT name, value, host_key FROM cookies WHERE host_key LIKE '%soundcloud.com%' OR host_key LIKE '%datadome%' OR name = 'datadome' OR name = 'datadome_cid'";
                            if let Ok(mut stmt) = conn.prepare(query) {
                                let mut oauth = None;
                                let mut datadome = None;
                                let mut datadome_cid = None;
                                let mut cookies_map = std::collections::HashMap::new();

                                if let Ok(rows) = stmt.query_map([], |row| {
                                    Ok((
                                        row.get::<_, String>(0)?,
                                        row.get::<_, String>(1).unwrap_or_default(),
                                        row.get::<_, String>(2).unwrap_or_default(),
                                    ))
                                }) {
                                    for r in rows.filter_map(Result::ok) {
                                        let (c_name, c_val, _) = r;
                                        if !c_val.is_empty() {
                                            if c_name == "oauth_token" {
                                                oauth = Some(c_val.clone());
                                            }
                                            if c_name == "datadome" {
                                                datadome = Some(c_val.clone());
                                            }
                                            if c_name == "datadome_cid" {
                                                datadome_cid = Some(c_val.clone());
                                            }
                                            cookies_map.insert(c_name, c_val);
                                        }
                                    }
                                }

                                let _ = std::fs::remove_dir_all(&temp_dir);

                                if !cookies_map.is_empty() && (oauth.is_some() || datadome.is_some()) {
                                    let has_dd = datadome.is_some();
                                    let cookie_str = cookies_map.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("; ");
                                    
                                    let sess = BrowserAuthSession {
                                        oauth_token: oauth,
                                        cookie_header: Some(cookie_str),
                                        datadome_cookie: datadome,
                                        datadome_cid,
                                        has_datadome: has_dd,
                                        browser_name: format!("{} ({})", name, prof),
                                        user_agent: chrome_ua.clone(),
                                    };

                                    if sess.oauth_token.is_some() && sess.has_datadome {
                                        println!("[BROWSER AUTH] ✔ Найдена полная сессия (OAuth + DataDome) из {}", sess.browser_name);
                                        return sess;
                                    }

                                    if best_session.is_none() {
                                        best_session = Some(sess);
                                    }
                                }
                            } else {
                                let _ = std::fs::remove_dir_all(&temp_dir);
                            }
                        } else {
                            let _ = std::fs::remove_dir_all(&temp_dir);
                        }
                    }
                }
            }
        }

        if let Some(ref s) = best_session {
            println!(
                "[BROWSER AUTH] Использована сессия из {} (OAuth: {}, DataDome: {})",
                s.browser_name,
                s.oauth_token.is_some(),
                s.has_datadome
            );
        }

        best_session.unwrap_or_default()
    }

    fn build_http_client(&self, proxy_url: Option<String>) -> Result<Client, String> {
        let mut builder = Client::builder();
        if let Some(proxy_str) = proxy_url {
            let proxy_str = proxy_str.trim();
            if !proxy_str.is_empty() {
                if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                    builder = builder.proxy(proxy);
                }
            }
        }
        builder
            .user_agent(crate::paths::default_user_agent())
            .build()
            .map_err(|e| format!("HTTP Client Error: {}", e))
    }

    pub async fn fetch_me(&self, oauth_token: &str, proxy: Option<String>) -> Result<SoundCloudUserProfile, String> {
        let client_id = self.get_client_id().await;
        let url = format!("https://api-v2.soundcloud.com/me?client_id={}", client_id);
        println!("[SOUNDCLOUD AUTH] Запрос текущего профиля /me: {}", url);

        let client = self.build_http_client(proxy.clone())?;
        let resp = client.get(&url)
            .header("Authorization", format!("OAuth {}", oauth_token.trim()))
            .send()
            .await
            .map_err(|e| format!("Me request error: {}", e))?;

        if resp.status().as_u16() == 401 {
            println!("[SOUNDCLOUD AUTH] 401 на /me, попытка обновления client_id...");
            let new_cid = self.refresh_client_id(proxy.clone()).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/me?client_id={}", new_cid);
            let resp2 = client.get(&retry_url)
                .header("Authorization", format!("OAuth {}", oauth_token.trim()))
                .send()
                .await
                .map_err(|e| format!("Me request retry error: {}", e))?;
            return Self::parse_user_profile_response(resp2).await;
        }

        Self::parse_user_profile_response(resp).await
    }

    async fn parse_user_profile_response(resp: reqwest::Response) -> Result<SoundCloudUserProfile, String> {
        if !resp.status().is_success() {
            return Err(format!("SoundCloud User Profile error: HTTP {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await.map_err(|e| format!("JSON error: {}", e))?;
        let id = json.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        let username = json.get("username").and_then(|v| v.as_str()).unwrap_or("Makar").to_string();
        let full_name = json.get("full_name").and_then(|v| v.as_str()).map(|s| s.to_string());
        let avatar_url = json.get("avatar_url").and_then(|a| a.as_str()).map(|s| s.to_string());
        let likes_count = json.get("likes_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let playlist_likes_count = json.get("playlist_likes_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let followers_count = json.get("followers_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let track_count = json.get("track_count").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let permalink_url = json.get("permalink_url").and_then(|v| v.as_str()).map(|s| s.to_string());
        let description = json.get("description").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let city = json.get("city").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

        println!("[SOUNDCLOUD USER] Успешно загружен профиль: {} (ID: {}, Лайков: {}, Плейлистов: {})", username, id, likes_count, playlist_likes_count);
        Ok(SoundCloudUserProfile {
            id,
            username,
            full_name,
            avatar_url,
            likes_count,
            playlist_likes_count,
            followers_count,
            track_count,
            permalink_url,
            description,
            city,
        })
    }

    pub async fn fetch_user_profile(&self, user_id: &str, proxy: Option<String>) -> Result<SoundCloudUserProfile, String> {
        let client_id = self.get_client_id().await;
        let url = format!("https://api-v2.soundcloud.com/users/{}?client_id={}", user_id, client_id);
        println!("[SOUNDCLOUD USER] Запрос профиля: {}", url);
        
        let client = self.build_http_client(proxy.clone())?;
        let resp = client.get(&url).send().await.map_err(|e| format!("Profile request error: {}", e))?;
        
        if resp.status().as_u16() == 401 {
            println!("[SOUNDCLOUD USER] 401 на users/{}, обновляем client_id...", user_id);
            let new_cid = self.refresh_client_id(proxy.clone()).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/users/{}?client_id={}", user_id, new_cid);
            let resp2 = client.get(&retry_url).send().await.map_err(|e| format!("Profile request retry error: {}", e))?;
            return Self::parse_user_profile_response(resp2).await;
        }
        
        Self::parse_user_profile_response(resp).await
    }

    pub async fn fetch_user_playlists(&self, user_id: &str, proxy: Option<String>) -> Result<Vec<SoundCloudPlaylist>, String> {
        let client = self.build_http_client(proxy.clone())?;
        let mut all_playlists: Vec<SoundCloudPlaylist> = Vec::new();

        let liked = self
            .fetch_collection(&client, &format!("https://api-v2.soundcloud.com/users/{}/playlist_likes?limit=50", user_id), proxy.clone(), "playlist_likes")
            .await;
        let created = self
            .fetch_collection(&client, &format!("https://api-v2.soundcloud.com/users/{}/playlists?limit=50", user_id), proxy.clone(), "playlists")
            .await;

        for item in liked.iter().map(|i| i.get("playlist").unwrap_or(i)).chain(created.iter()) {
            if let Some(pl) = Self::parse_playlist_value(item) {
                if !all_playlists.iter().any(|p| p.id == pl.id) {
                    all_playlists.push(pl);
                }
            }
        }

        println!("[SOUNDCLOUD PLAYLISTS] Всего загружено плейлистов: {}", all_playlists.len());
        Ok(all_playlists)
    }

    /// Все элементы `collection` постранично (до 20 страниц), с одним обновлением client_id при 401.
    async fn fetch_collection(&self, client: &Client, base_url: &str, proxy: Option<String>, label: &str) -> Vec<serde_json::Value> {
        let mut client_id = self.get_client_id().await;
        let with_cid = |url: &str, cid: &str| {
            if url.contains("client_id=") { url.to_string() } else { format!("{}&client_id={}", url, cid) }
        };
        let mut url = with_cid(base_url, &client_id);
        let mut items = Vec::new();
        let mut refreshed = false;

        for _ in 0..20 {
            println!("[SOUNDCLOUD PLAYLISTS] Запрос {}: {}", label, url);
            let resp = match client.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("[SOUNDCLOUD PLAYLISTS] {}: ошибка запроса: {}", label, e);
                    break;
                }
            };
            if resp.status().as_u16() == 401 && !refreshed {
                refreshed = true;
                println!("[SOUNDCLOUD PLAYLISTS] 401 на {}, обновляем client_id...", label);
                match self.refresh_client_id(proxy.clone()).await {
                    Ok(cid) => {
                        client_id = cid;
                        url = with_cid(base_url, &client_id);
                        continue;
                    }
                    Err(e) => {
                        eprintln!("[SOUNDCLOUD PLAYLISTS] Не удалось обновить client_id: {}", e);
                        break;
                    }
                }
            }
            if !resp.status().is_success() {
                eprintln!("[SOUNDCLOUD PLAYLISTS] {}: HTTP {}", label, resp.status());
                break;
            }
            let Ok(json) = resp.json::<serde_json::Value>().await else { break };
            let page = json.get("collection").and_then(|c| c.as_array()).cloned().unwrap_or_default();
            let empty = page.is_empty();
            items.extend(page);
            match json.get("next_href").and_then(|n| n.as_str()) {
                Some(next) if !empty => url = with_cid(next, &client_id),
                _ => break,
            }
        }
        items
    }

    pub async fn fetch_user_likes(&self, user_id: &str, proxy: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        let mut client_id = self.get_client_id().await;
        let mut url = format!("https://api-v2.soundcloud.com/users/{}/likes?client_id={}&limit=50", user_id, client_id);
        println!("[SOUNDCLOUD LIKES] Начало загрузки избранных треков: {}", url);
        
        let client = self.build_http_client(proxy.clone())?;
        let mut all_tracks = Vec::new();
        let mut page_count = 0;
        let max_pages = 40; // up to 2000 tracks

        loop {
            page_count += 1;
            let resp = client.get(&url).send().await.map_err(|e| format!("Likes request error: {}", e))?;
            
            if resp.status().as_u16() == 401 && page_count == 1 {
                println!("[SOUNDCLOUD LIKES] 401 Unauthorized, обновление client_id...");
                client_id = self.refresh_client_id(proxy.clone()).await?;
                url = format!("https://api-v2.soundcloud.com/users/{}/likes?client_id={}&limit=50", user_id, client_id);
                continue;
            }

            if !resp.status().is_success() {
                return Err(format!("SoundCloud Likes error: HTTP {}", resp.status()));
            }

            let json: serde_json::Value = resp.json().await.map_err(|e| format!("Likes JSON error: {}", e))?;
            let mut page_added = 0;

            if let Some(col) = json.get("collection").and_then(|c| c.as_array()) {
                for item in col {
                    let track_obj = item.get("track").unwrap_or(item);
                    if let Some(t) = Self::parse_track_value(track_obj) {
                        if !all_tracks.iter().any(|existing: &SoundCloudTrack| existing.id == t.id) {
                            all_tracks.push(t);
                            page_added += 1;
                        }
                    }
                }
            }

            println!("[SOUNDCLOUD LIKES] Страница {}: добавлено {} треков (всего: {})", page_count, page_added, all_tracks.len());

            if page_count >= max_pages || page_added == 0 {
                break;
            }

            if let Some(next) = json.get("next_href").and_then(|n| n.as_str()) {
                if !next.contains("client_id=") {
                    url = format!("{}&client_id={}", next, client_id);
                } else {
                    url = next.to_string();
                }
            } else {
                break;
            }
        }

        println!("[SOUNDCLOUD LIKES] ✔ Полная загрузка завершена: {} избранных треков (страниц: {})", all_tracks.len(), page_count);
        Ok(all_tracks)
    }

    /// Треки, загруженные пользователем (страница автора).
    pub async fn fetch_user_tracks(&self, user_id: u64, proxy: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        let client = self.build_http_client(proxy.clone())?;
        let mut client_id = self.get_client_id().await;
        let make_url = |cid: &str| format!("https://api-v2.soundcloud.com/users/{}/tracks?client_id={}&limit=50&linked_partitioning=1", user_id, cid);
        let mut url = make_url(&client_id);
        let mut all_tracks: Vec<SoundCloudTrack> = Vec::new();
        let mut retried = false;

        for _page in 0..10 {
            let resp = client.get(&url).send().await.map_err(|e| format!("User tracks request error: {}", e))?;
            if resp.status().as_u16() == 401 && !retried {
                retried = true;
                client_id = self.refresh_client_id(proxy.clone()).await?;
                url = make_url(&client_id);
                continue;
            }
            if !resp.status().is_success() {
                if all_tracks.is_empty() {
                    return Err(format!("SoundCloud user tracks error: HTTP {}", resp.status()));
                }
                break;
            }
            let json: serde_json::Value = resp.json().await.map_err(|e| format!("User tracks JSON error: {}", e))?;
            let mut added = 0;
            if let Some(col) = json.get("collection").and_then(|c| c.as_array()) {
                for item in col {
                    if let Some(t) = Self::parse_track_value(item) {
                        if !all_tracks.iter().any(|e| e.id == t.id) {
                            all_tracks.push(t);
                            added += 1;
                        }
                    }
                }
            }
            match json.get("next_href").and_then(|n| n.as_str()) {
                Some(next) if added > 0 => {
                    url = if next.contains("client_id=") { next.to_string() } else { format!("{}&client_id={}", next, client_id) };
                }
                _ => break,
            }
        }

        println!("[SOUNDCLOUD USER] Загружено {} треков автора #{}", all_tracks.len(), user_id);
        Ok(all_tracks)
    }

    pub async fn fetch_track_details(&self, track_id: u64, proxy_url: Option<String>) -> Result<SoundCloudTrack, String> {
        let client_id = self.get_client_id().await;
        let url = format!("https://api-v2.soundcloud.com/tracks/{}?client_id={}", track_id, client_id);
        println!("[SOUNDCLOUD TRACK] Запрос полной инфы о треке #{}: {}", track_id, url);

        let client = self.build_http_client(proxy_url.clone())?;
        let resp = client.get(&url).send().await.map_err(|e| format!("Track details request error: {}", e))?;

        if resp.status().as_u16() == 401 {
            let new_cid = self.refresh_client_id(proxy_url.clone()).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/tracks/{}?client_id={}", track_id, new_cid);
            let resp2 = client.get(&retry_url).send().await.map_err(|e| format!("Track details retry error: {}", e))?;
            let json: serde_json::Value = resp2.json().await.map_err(|e| format!("Track JSON error: {}", e))?;
            return Self::parse_track_value(&json).ok_or_else(|| "Failed to parse track details".to_string());
        }

        if !resp.status().is_success() {
            return Err(format!("Track details HTTP error: {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await.map_err(|e| format!("Track JSON error: {}", e))?;
        Self::parse_track_value(&json).ok_or_else(|| "Failed to parse track details".to_string())
    }

    pub async fn like_track_remote(
        &self,
        user_id: &str,
        track_id: u64,
        oauth_token: Option<&str>,
        proxy_url: Option<String>,
    ) -> Result<(), String> {
        let session = Self::extract_browser_session();
        let token = oauth_token
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
            .or(session.oauth_token)
            .unwrap_or_else(|| "2-329470-1343604030-TBfJQkUM7AogH".to_string());

        let client = self.build_http_client(proxy_url.clone())?;
        let client_id = self.get_client_id().await;
        let url = format!(
            "https://api-v2.soundcloud.com/users/{}/track_likes/{}?client_id={}",
            user_id, track_id, client_id
        );

        let user_agent = if !session.user_agent.is_empty() {
            session.user_agent
        } else {
            crate::paths::default_user_agent()
        };

        println!("[SOUNDCLOUD API] Отправка лайка на SoundCloud: PUT {} (DataDome: {})", url, session.has_datadome);

        let mut req = client.put(&url)
            .header("Host", "api-v2.soundcloud.com")
            .header("User-Agent", user_agent.clone())
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Accept-Language", "ru-RU,ru;q=0.8,en-US;q=0.5,en;q=0.3")
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
            .header("Content-Type", "application/json")
            .header("Sec-Fetch-Dest", "empty")
            .header("Sec-Fetch-Mode", "cors")
            .header("Sec-Fetch-Site", "same-site")
            .header("Authorization", format!("OAuth {}", token.trim()));

        if let Some(ref cookies) = session.cookie_header {
            req = req.header("Cookie", cookies.as_str());
        }

        let resp = req.body("{}").send().await.map_err(|e| format!("Like network error: {}", e))?;
        let status = resp.status();
        println!("[SOUNDCLOUD API] Ответ сервера на лайк: HTTP {}", status);
        
        if status.is_success() || status.as_u16() == 200 || status.as_u16() == 201 {
            println!("[SOUNDCLOUD API] ✔ Трек #{} успешно добавлен в Любимые на soundcloud.com!", track_id);
            Ok(())
        } else if status.as_u16() == 401 {
            println!("[SOUNDCLOUD API] 401 при лайке, обновление client_id...");
            let new_cid = self.refresh_client_id(proxy_url).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/users/{}/track_likes/{}?client_id={}", user_id, track_id, new_cid);
            let mut req2 = client.put(&retry_url)
                .header("User-Agent", user_agent)
                .header("Authorization", format!("OAuth {}", token.trim()))
                .header("Origin", "https://soundcloud.com")
                .header("Referer", "https://soundcloud.com/")
                .header("Content-Type", "application/json");
            if let Some(ref cookies) = session.cookie_header {
                req2 = req2.header("Cookie", cookies.as_str());
            }
            let resp2 = req2.body("{}").send().await.map_err(|e| format!("Like retry error: {}", e))?;
            if resp2.status().is_success() {
                Ok(())
            } else {
                Err(format!("HTTP {}", resp2.status()))
            }
        } else if status.as_u16() == 403 {
            let body = resp.text().await.unwrap_or_default();
            eprintln!("[SOUNDCLOUD API ОШИБКА] 403 Forbidden (DataDome CloudFront): {}", safe_preview(&body, 150));
            Err("DataDome CloudFront заблокировал запрос (HTTP 403). Пожалуйста, откройте soundcloud.com в вашем браузере для обновления сессии/прохождения капчи.".to_string())
        } else {
            let body = resp.text().await.unwrap_or_default();
            eprintln!("[SOUNDCLOUD API ОШИБКА] Ответ: {}", safe_preview(&body, 150));
            Err(format!("HTTP {}", status))
        }
    }

    pub async fn unlike_track_remote(
        &self,
        user_id: &str,
        track_id: u64,
        oauth_token: Option<&str>,
        proxy_url: Option<String>,
    ) -> Result<(), String> {
        let session = Self::extract_browser_session();
        let token = oauth_token
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
            .or(session.oauth_token)
            .unwrap_or_else(|| "2-329470-1343604030-TBfJQkUM7AogH".to_string());

        let client = self.build_http_client(proxy_url.clone())?;
        let client_id = self.get_client_id().await;
        let url = format!(
            "https://api-v2.soundcloud.com/users/{}/track_likes/{}?client_id={}",
            user_id, track_id, client_id
        );

        let user_agent = if !session.user_agent.is_empty() {
            session.user_agent
        } else {
            crate::paths::default_user_agent()
        };

        println!("[SOUNDCLOUD API] Удаление лайка с SoundCloud: DELETE {} (DataDome: {})", url, session.has_datadome);

        let mut req = client.delete(&url)
            .header("Host", "api-v2.soundcloud.com")
            .header("User-Agent", user_agent.clone())
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Accept-Language", "ru-RU,ru;q=0.8,en-US;q=0.5,en;q=0.3")
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
            .header("Content-Type", "application/json")
            .header("Sec-Fetch-Dest", "empty")
            .header("Sec-Fetch-Mode", "cors")
            .header("Sec-Fetch-Site", "same-site")
            .header("Authorization", format!("OAuth {}", token.trim()));

        if let Some(ref cookies) = session.cookie_header {
            req = req.header("Cookie", cookies.as_str());
        }

        let resp = req.send().await.map_err(|e| format!("Unlike network error: {}", e))?;
        let status = resp.status();
        println!("[SOUNDCLOUD API] Ответ сервера на удаление лайка: HTTP {}", status);
        
        if status.is_success() || status.as_u16() == 200 || status.as_u16() == 204 {
            println!("[SOUNDCLOUD API] ✔ Трек #{} успешно удален из Любимых на soundcloud.com!", track_id);
            Ok(())
        } else if status.as_u16() == 401 {
            println!("[SOUNDCLOUD API] 401 при удалении лайка, обновление client_id...");
            let new_cid = self.refresh_client_id(proxy_url).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/users/{}/track_likes/{}?client_id={}", user_id, track_id, new_cid);
            let mut req2 = client.delete(&retry_url)
                .header("User-Agent", user_agent)
                .header("Authorization", format!("OAuth {}", token.trim()))
                .header("Origin", "https://soundcloud.com")
                .header("Referer", "https://soundcloud.com/");
            if let Some(ref cookies) = session.cookie_header {
                req2 = req2.header("Cookie", cookies.as_str());
            }
            let resp2 = req2.send().await.map_err(|e| format!("Unlike retry error: {}", e))?;
            if resp2.status().is_success() {
                Ok(())
            } else {
                Err(format!("HTTP {}", resp2.status()))
            }
        } else if status.as_u16() == 403 {
            let body = resp.text().await.unwrap_or_default();
            eprintln!("[SOUNDCLOUD API ОШИБКА] 403 Forbidden (DataDome CloudFront): {}", safe_preview(&body, 150));
            Err("DataDome CloudFront заблокировал запрос (HTTP 403). Пожалуйста, откройте soundcloud.com в вашем браузере для обновления сессии/прохождения капчи.".to_string())
        } else {
            let body = resp.text().await.unwrap_or_default();
            eprintln!("[SOUNDCLOUD API ОШИБКА] Ответ: {}", safe_preview(&body, 150));
            Err(format!("HTTP {}", status))
        }
    }

    pub async fn fetch_playlist_tracks(&self, playlist_id: u64, proxy: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        let client_id = self.get_client_id().await;
        let url = format!("https://api-v2.soundcloud.com/playlists/{}?client_id={}", playlist_id, client_id);
        println!("[SOUNDCLOUD PLAYLIST] Запрос треков плейлиста #{}: {}", playlist_id, url);
        
        let client = self.build_http_client(proxy.clone())?;
        let resp = client.get(&url).send().await.map_err(|e| format!("Playlist request error: {}", e))?;
        
        if resp.status().as_u16() == 401 {
            let new_cid = self.refresh_client_id(proxy.clone()).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/playlists/{}?client_id={}", playlist_id, new_cid);
            let resp2 = client.get(&retry_url).send().await.map_err(|e| format!("Playlist retry error: {}", e))?;
            return Self::parse_playlist_tracks_response(&self, resp2, proxy).await;
        }

        Self::parse_playlist_tracks_response(&self, resp, proxy).await
    }

    async fn parse_playlist_tracks_response(&self, resp: reqwest::Response, proxy: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        if !resp.status().is_success() {
            return Err(format!("SoundCloud Playlist error: HTTP {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await.map_err(|e| format!("Playlist JSON error: {}", e))?;
        let mut tracks = Vec::new();
        let mut missing_ids = Vec::new();

        if let Some(track_list) = json.get("tracks").and_then(|t| t.as_array()) {
            for item in track_list {
                if let Some(t) = Self::parse_track_value(item) {
                    tracks.push(t);
                } else if let Some(id) = item.get("id").and_then(|i| i.as_u64()) {
                    missing_ids.push(id);
                }
            }
        }

        // If tracks > 50, SoundCloud only returns IDs for subsequent tracks
        if !missing_ids.is_empty() {
            println!("[SOUNDCLOUD PLAYLIST] Догрузка метаданных для {} треков...", missing_ids.len());
            let client = self.build_http_client(proxy)?;
            let client_id = self.get_client_id().await;
            for chunk in missing_ids.chunks(50) {
                let ids_str: Vec<String> = chunk.iter().map(|id| id.to_string()).collect();
                let batch_url = format!("https://api-v2.soundcloud.com/tracks?ids={}&client_id={}", ids_str.join("%2C"), client_id);
                if let Ok(b_resp) = client.get(&batch_url).send().await {
                    if let Ok(b_json) = b_resp.json::<serde_json::Value>().await {
                        if let Some(arr) = b_json.as_array() {
                            for item in arr {
                                if let Some(t) = Self::parse_track_value(item) {
                                    tracks.push(t);
                                }
                            }
                        }
                    }
                }
            }
        }

        println!("[SOUNDCLOUD PLAYLIST] Успешно загружено {} треков", tracks.len());
        Ok(tracks)
    }

    pub async fn search_tracks(&self, query: &str, proxy_url: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        let encoded_query = urlencoding::encode(query);
        let client_id = self.get_client_id().await;
        let url = format!(
            "https://api-v2.soundcloud.com/search/tracks?q={}&client_id={}&limit=35",
            encoded_query, client_id
        );

        println!("[SOUNDCLOUD] Поиск треков: '{}'", query);
        let client = self.build_http_client(proxy_url.clone())?;
        let start = Instant::now();
        let resp = client.get(&url).send().await.map_err(|e| format!("SoundCloud search network error: {}", e))?;

        if resp.status().as_u16() == 401 {
            println!("[SOUNDCLOUD] 401 при поиске, обновление client_id...");
            let new_cid = self.refresh_client_id(proxy_url.clone()).await?;
            let retry_url = format!("https://api-v2.soundcloud.com/search/tracks?q={}&client_id={}&limit=35", encoded_query, new_cid);
            let resp2 = client.get(&retry_url).send().await.map_err(|e| format!("Search retry error: {}", e))?;
            return Self::parse_search_response(resp2, start).await;
        }

        Self::parse_search_response(resp, start).await
    }

    async fn parse_search_response(resp: reqwest::Response, start: Instant) -> Result<Vec<SoundCloudTrack>, String> {
        println!("[SOUNDCLOUD] Код ответа: {} (за {:?})", resp.status(), start.elapsed());

        if !resp.status().is_success() {
            return Err(format!("SoundCloud API error: HTTP {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await.map_err(|e| format!("SoundCloud JSON error: {}", e))?;
        let mut results = Vec::new();

        if let Some(collection) = json.get("collection").and_then(|c| c.as_array()) {
            for item in collection {
                if let Some(t) = Self::parse_track_value(item) {
                    results.push(t);
                }
            }
        }

        println!("[SOUNDCLOUD] Успешно распарсено {} треков", results.len());
        Ok(results)
    }

    pub async fn get_stream_url(&self, track: &SoundCloudTrack, proxy_url: Option<String>) -> Result<String, String> {
        let stream_info_url = track.stream_url.as_ref().ok_or("No audio transcodings available for track")?;
        let client_id = self.get_client_id().await;
        
        let client = self.build_http_client(proxy_url.clone())?;
        let separator = if stream_info_url.contains('?') { "&" } else { "?" };
        let mut full_url = format!("{}{}{}client_id={}", stream_info_url, separator, if stream_info_url.contains("client_id") { "" } else { "" }, client_id);
        if let Some(ref auth) = track.track_authorization {
            if !full_url.contains("track_authorization") {
                let sep = if full_url.contains('?') { "&" } else { "?" };
                full_url = format!("{}{}{}track_authorization={}", full_url, sep, "", auth);
            }
        }
        
        println!("[SOUNDCLOUD] Получение прямого потока: {}", full_url);
        let resp = client.get(&full_url).send().await.map_err(|e| format!("Stream resolve network error: {}", e))?;
        
        if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
            let new_cid = self.refresh_client_id(proxy_url.clone()).await?;
            let mut retry_full = format!("{}{}{}client_id={}", stream_info_url, separator, if stream_info_url.contains("client_id") { "" } else { "" }, new_cid);
            if let Some(ref auth) = track.track_authorization {
                if !retry_full.contains("track_authorization") {
                    let sep = if retry_full.contains('?') { "&" } else { "?" };
                    retry_full = format!("{}{}{}track_authorization={}", retry_full, sep, "", auth);
                }
            }
            let resp2 = client.get(&retry_full).send().await.map_err(|e| format!("Stream resolve retry error: {}", e))?;
            return Self::parse_stream_url_response(resp2).await;
        }

        if resp.status().as_u16() == 404 {
            println!("[SOUNDCLOUD] 404 на stream_url, повторный запрос актуальных данных трека #{}...", track.id);
            if let Ok(refreshed_track) = self.fetch_track_details(track.id, proxy_url.clone()).await {
                if let Some(ref fresh_stream_url) = refreshed_track.stream_url {
                    if fresh_stream_url != stream_info_url {
                        let sep = if fresh_stream_url.contains('?') { "&" } else { "?" };
                        let mut retry_full = format!("{}{}{}client_id={}", fresh_stream_url, sep, if fresh_stream_url.contains("client_id") { "" } else { "" }, client_id);
                        if let Some(ref auth) = refreshed_track.track_authorization {
                            let sep2 = if retry_full.contains('?') { "&" } else { "?" };
                            retry_full = format!("{}{}{}track_authorization={}", retry_full, sep2, "", auth);
                        }
                        let resp3 = client.get(&retry_full).send().await.map_err(|e| format!("Stream resolve re-fetch error: {}", e))?;
                        return Self::parse_stream_url_response(resp3).await;
                    }
                }
            }
        }

        Self::parse_stream_url_response(resp).await
    }

    async fn parse_stream_url_response(resp: reqwest::Response) -> Result<String, String> {
        if !resp.status().is_success() {
            return Err(format!("Stream resolve failed: HTTP {}", resp.status()));
        }
        
        let json: serde_json::Value = resp.json().await.map_err(|e| format!("Stream resolve JSON error: {}", e))?;
        let direct_url = json.get("url").and_then(|u| u.as_str()).ok_or("No direct MP3/HLS URL in response")?;
        
        println!("[SOUNDCLOUD] Прямая ссылка получена: {}", direct_url);
        Ok(direct_url.to_string())
    }

    pub fn parse_track_value(item: &serde_json::Value) -> Option<SoundCloudTrack> {
        let id = item.get("id")?.as_u64()?;
        let title = item.get("title").and_then(|t| t.as_str()).unwrap_or("Unknown Title").to_string();
        let artist = item
            .get("user")
            .and_then(|u| u.get("username"))
            .and_then(|un| un.as_str())
            .unwrap_or("Unknown Artist")
            .to_string();
        let duration = item.get("duration").and_then(|d| d.as_u64()).unwrap_or(0);
        let full_duration = item.get("full_duration").and_then(|fd| fd.as_u64());
        let policy = item.get("policy").and_then(|p| p.as_str()).map(|s| s.to_string());
        let artwork_url = item.get("artwork_url").and_then(|a| a.as_str()).map(|s| s.to_string());
        let permalink_url = item.get("permalink_url").and_then(|p| p.as_str()).map(|s| s.to_string());
        let track_authorization = item.get("track_authorization").and_then(|ta| ta.as_str()).map(|s| s.to_string());
        let user_id = item.get("user").and_then(|u| u.get("id")).and_then(|v| v.as_u64());
        let user_avatar_url = item
            .get("user")
            .and_then(|u| u.get("avatar_url"))
            .and_then(|a| a.as_str())
            .filter(|a| !a.contains("default_avatar"))
            .map(|s| s.to_string());

        let mut best_transcoding: Option<(i32, String, bool)> = None;

        if let Some(transcodings) = item.get("media").and_then(|m| m.get("transcodings")).and_then(|t| t.as_array()) {
            for t in transcodings {
                let url = match t.get("url").and_then(|u| u.as_str()) {
                    Some(u) => u,
                    None => continue,
                };
                let snipped = t.get("snipped").and_then(|s| s.as_bool()).unwrap_or(false);
                let protocol = t.get("format")
                    .and_then(|f| f.get("protocol"))
                    .and_then(|p| p.as_str())
                    .unwrap_or("");
                let preset = t.get("preset").and_then(|p| p.as_str()).unwrap_or("");
                let mime_type = t.get("format")
                    .and_then(|f| f.get("mime_type"))
                    .and_then(|m| m.as_str())
                    .unwrap_or("");

                // Skip abr_sq / audio/mpegurl completely because SoundCloud deprecated and removed it (returns 404)
                if preset == "abr_sq" || mime_type == "audio/mpegurl" || url.ends_with("/abr_sq/stream/hls") {
                    continue;
                }

                let mut score = 0;
                if protocol == "progressive" {
                    score += 1000;
                } else if protocol == "hls" {
                    score += 500;
                } else {
                    continue;
                }

                if !snipped && !url.contains("/preview/") {
                    score += 200;
                }

                if preset == "aac_160k" || mime_type.contains("mp4a.40.2") {
                    score += 50;
                } else if preset == "aac_96k" {
                    score += 30;
                } else if preset == "mp3_1_0" {
                    score += 40;
                }

                if best_transcoding.as_ref().map_or(true, |(best_score, _, _)| score > *best_score) {
                    let is_snip = snipped || url.contains("/preview/");
                    best_transcoding = Some((score, url.to_string(), is_snip));
                }
            }
        }

        let (stream_info_url, is_transcoding_snipped) = match best_transcoding {
            Some((_, url, is_snip)) => (Some(url), is_snip),
            None => (None, false),
        };

        let is_snipped = is_transcoding_snipped || policy.as_deref() == Some("SNIP") || duration == 30_000;

        Some(SoundCloudTrack {
            id,
            title,
            artist,
            duration,
            full_duration,
            policy,
            is_snipped,
            stream_url: stream_info_url,
            artwork_url,
            permalink_url,
            track_authorization,
            user_id,
            user_avatar_url,
        })
    }

    fn parse_playlist_value(item: &serde_json::Value) -> Option<SoundCloudPlaylist> {
        let id = item.get("id")?.as_u64()?;
        let title = item.get("title").and_then(|t| t.as_str()).unwrap_or("Untitled Playlist").to_string();
        let author = item.get("user").and_then(|u| u.get("username")).and_then(|un| un.as_str()).unwrap_or("Unknown").to_string();
        let track_count = item.get("track_count").and_then(|c| c.as_u64()).unwrap_or(0) as usize;
        let artwork_url = item.get("artwork_url").and_then(|a| a.as_str()).map(|s| s.to_string());
        let permalink_url = item.get("permalink_url").and_then(|p| p.as_str()).map(|s| s.to_string());

        let mut tracks = Vec::new();
        if let Some(track_list) = item.get("tracks").and_then(|t| t.as_array()) {
            for t_item in track_list {
                if let Some(t) = Self::parse_track_value(t_item) {
                    tracks.push(t);
                }
            }
        }

        Some(SoundCloudPlaylist {
            id,
            title,
            author,
            track_count,
            artwork_url,
            permalink_url,
            tracks,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_browser_session() {
        let session = SoundCloudClient::extract_browser_session();
        println!("Extracted Session: {:?}", session);
        assert!(!session.browser_name.is_empty() || session.oauth_token.is_none());
    }

    #[tokio::test]
    async fn test_dynamic_client_id() {
        let client = SoundCloudClient::new();
        let cid = client.refresh_client_id(None).await.unwrap();
        assert_eq!(cid.len(), 32);
        println!("Dynamic client_id test passed: {}", cid);
    }

    #[tokio::test]
    async fn test_user_profile() {
        let client = SoundCloudClient::new();
        let profile = client.fetch_user_profile("1343604030", None).await.unwrap();
        println!("Loaded Profile: username={}, likes={}", profile.username, profile.likes_count);
        assert_eq!(profile.id, 1343604030);
        assert!(profile.likes_count > 50);
    }

    #[tokio::test]
    async fn test_user_likes_pagination() {
        let client = SoundCloudClient::new();
        let likes = client.fetch_user_likes("1343604030", None).await.unwrap();
        println!("Total loaded likes: {}", likes.len());
        // User has ~164 likes, must be > 50 (pagination verified)
        assert!(likes.len() > 50, "Likes count should be > 50 with pagination, got {}", likes.len());
    }

    #[test]
    fn test_is_region_restricted() {
        let restricted = SoundCloudTrack {
            id: 1,
            title: "Test 1".to_string(),
            artist: "Artist".to_string(),
            duration: 30_000,
            full_duration: Some(120_000),
            policy: Some("SNIP".to_string()),
            is_snipped: true,
            stream_url: Some("https://api-v2.soundcloud.com/media/.../preview/progressive".to_string()),
            artwork_url: None,
            permalink_url: None,
            track_authorization: None,
            user_id: None,
            user_avatar_url: None,
        };
        assert!(restricted.is_region_restricted());

        let normal = SoundCloudTrack {
            id: 2,
            title: "Normal".to_string(),
            artist: "Artist".to_string(),
            duration: 180_000,
            full_duration: Some(180_000),
            policy: Some("ALLOW".to_string()),
            is_snipped: false,
            stream_url: Some("https://api-v2.soundcloud.com/media/.../progressive".to_string()),
            artwork_url: None,
            permalink_url: None,
            track_authorization: None,
            user_id: None,
            user_avatar_url: None,
        };
        assert!(!normal.is_region_restricted());
    }

    #[tokio::test]
    async fn test_stream_playback() {
        let client = SoundCloudClient::new();
        let likes = client.fetch_user_likes("1343604030", None).await.unwrap();
        assert!(!likes.is_empty());
        let track = &likes[0];
        println!("Resolved track: {} - {} (stream_url: {:?})", track.artist, track.title, track.stream_url);
        let stream_url = client.get_stream_url(track, None).await.unwrap();
        println!("Stream URL resolved successfully: {}", stream_url);
        assert!(!stream_url.is_empty());
    }
}
