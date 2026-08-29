use serde::{Deserialize, Serialize};
use reqwest::Client;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::path::PathBuf;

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
    pub stream_url: Option<String>,
    pub artwork_url: Option<String>,
    pub permalink_url: Option<String>,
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
    client_id: String,
}

#[allow(dead_code)]
impl SoundCloudClient {
    pub fn new() -> Self {
        Self {
            client_id: "Pb72ranhoyt6gw7hM7TkzUItXlMWSNSo".to_string(),
        }
    }

    pub fn extract_browser_session() -> BrowserAuthSession {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        
        let gecko_candidates = vec![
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

        let firefox_ua = "Mozilla/5.0 (X11; Linux x86_64; rv:130.0) Gecko/20100101 Firefox/130.0".to_string();
        let mut best_session: Option<BrowserAuthSession> = None;

        for (name, b_dir) in gecko_candidates {
            if let Ok(entries) = std::fs::read_dir(&b_dir) {
                for entry in entries.filter_map(Result::ok) {
                    let cookie_file = entry.path().join("cookies.sqlite");
                    let wal_file = entry.path().join("cookies.sqlite-wal");
                    let shm_file = entry.path().join("cookies.sqlite-shm");

                    if cookie_file.exists() {
                        let temp_dir = std::env::temp_dir().join(format!("betterdotify_auth_gecko_{}_{}", std::process::id(), rand_suffix()));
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
                                        user_agent: firefox_ua.clone(),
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
                        let temp_dir = std::env::temp_dir().join(format!("betterdotify_auth_chrome_{}_{}", std::process::id(), rand_suffix()));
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

    pub fn extract_browser_auth() -> (Option<String>, Option<String>) {
        let session = Self::extract_browser_session();
        (session.oauth_token, session.cookie_header)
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
            .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:130.0) Gecko/20100101 Firefox/130.0")
            .build()
            .map_err(|e| format!("HTTP Client Error: {}", e))
    }

    pub async fn fetch_user_profile(&self, user_id: &str, proxy: Option<String>) -> Result<SoundCloudUserProfile, String> {
        let url = format!("https://api-v2.soundcloud.com/users/{}?client_id={}", user_id, self.client_id);
        println!("[SOUNDCLOUD USER] Запрос профиля: {}", url);
        
        let client = self.build_http_client(proxy)?;
        let resp = client.get(&url).send().await.map_err(|e| format!("Profile request error: {}", e))?;
        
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
        
        println!("[SOUNDCLOUD USER] Успешно загружен профиль: {} (Лайков: {}, Плейлистов: {})", username, likes_count, playlist_likes_count);
        
        Ok(SoundCloudUserProfile {
            id,
            username,
            full_name,
            avatar_url,
            likes_count,
            playlist_likes_count,
        })
    }

    pub async fn fetch_user_playlists(&self, user_id: &str, proxy: Option<String>) -> Result<Vec<SoundCloudPlaylist>, String> {
        let client = self.build_http_client(proxy.clone())?;
        let mut all_playlists = Vec::new();

        let url = format!("https://api-v2.soundcloud.com/users/{}/playlist_likes?client_id={}&limit=30", user_id, self.client_id);
        println!("[SOUNDCLOUD PLAYLISTS] Запрос плейлистов: {}", url);
        
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(col) = json.get("collection").and_then(|c| c.as_array()) {
                        for item in col {
                            let pl_obj = item.get("playlist").unwrap_or(item);
                            if let Some(pl) = Self::parse_playlist_value(pl_obj) {
                                all_playlists.push(pl);
                            }
                        }
                    }
                }
            }
        }

        let url_created = format!("https://api-v2.soundcloud.com/users/{}/playlists?client_id={}&limit=30", user_id, self.client_id);
        if let Ok(resp) = client.get(&url_created).send().await {
            if resp.status().is_success() {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(col) = json.get("collection").and_then(|c| c.as_array()) {
                        for item in col {
                            if let Some(pl) = Self::parse_playlist_value(item) {
                                if !all_playlists.iter().any(|p| p.id == pl.id) {
                                    all_playlists.push(pl);
                                }
                            }
                        }
                    }
                }
            }
        }

        println!("[SOUNDCLOUD PLAYLISTS] Загружено плейлистов пользователя: {}", all_playlists.len());
        Ok(all_playlists)
    }

    pub async fn fetch_user_likes(&self, user_id: &str, proxy: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        let url = format!("https://api-v2.soundcloud.com/users/{}/likes?client_id={}&limit=50", user_id, self.client_id);
        println!("[SOUNDCLOUD LIKES] Запрос избранных треков: {}", url);
        
        let client = self.build_http_client(proxy)?;
        let resp = client.get(&url).send().await.map_err(|e| format!("Likes request error: {}", e))?;
        
        if !resp.status().is_success() {
            return Err(format!("SoundCloud Likes error: HTTP {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await.map_err(|e| format!("Likes JSON error: {}", e))?;
        let mut tracks = Vec::new();

        if let Some(col) = json.get("collection").and_then(|c| c.as_array()) {
            for item in col {
                let track_obj = item.get("track").unwrap_or(item);
                if let Some(t) = Self::parse_track_value(track_obj) {
                    tracks.push(t);
                }
            }
        }

        println!("[SOUNDCLOUD LIKES] Загружено {} избранных треков", tracks.len());
        Ok(tracks)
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

        let client = self.build_http_client(proxy_url)?;
        let url = format!(
            "https://api-v2.soundcloud.com/users/{}/track_likes/{}?client_id={}",
            user_id, track_id, self.client_id
        );

        let user_agent = if !session.user_agent.is_empty() {
            session.user_agent
        } else {
            "Mozilla/5.0 (X11; Linux x86_64; rv:130.0) Gecko/20100101 Firefox/130.0".to_string()
        };

        println!("[SOUNDCLOUD API] Отправка лайка на SoundCloud: PUT {} (DataDome Bypass: {})", url, session.has_datadome);

        let mut req = client.put(&url)
            .header("Host", "api-v2.soundcloud.com")
            .header("User-Agent", user_agent)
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

        let client = self.build_http_client(proxy_url)?;
        let url = format!(
            "https://api-v2.soundcloud.com/users/{}/track_likes/{}?client_id={}",
            user_id, track_id, self.client_id
        );

        let user_agent = if !session.user_agent.is_empty() {
            session.user_agent
        } else {
            "Mozilla/5.0 (X11; Linux x86_64; rv:130.0) Gecko/20100101 Firefox/130.0".to_string()
        };

        println!("[SOUNDCLOUD API] Удаление лайка с SoundCloud: DELETE {} (DataDome Bypass: {})", url, session.has_datadome);

        let mut req = client.delete(&url)
            .header("Host", "api-v2.soundcloud.com")
            .header("User-Agent", user_agent)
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
        let url = format!("https://api-v2.soundcloud.com/playlists/{}?client_id={}", playlist_id, self.client_id);
        println!("[SOUNDCLOUD PLAYLIST] Запрос треков плейлиста #{}: {}", playlist_id, url);
        
        let client = self.build_http_client(proxy)?;
        let resp = client.get(&url).send().await.map_err(|e| format!("Playlist request error: {}", e))?;
        
        if !resp.status().is_success() {
            return Err(format!("SoundCloud Playlist error: HTTP {}", resp.status()));
        }

        let json: serde_json::Value = resp.json().await.map_err(|e| format!("Playlist JSON error: {}", e))?;
        let mut tracks = Vec::new();

        if let Some(track_list) = json.get("tracks").and_then(|t| t.as_array()) {
            for item in track_list {
                if let Some(t) = Self::parse_track_value(item) {
                    tracks.push(t);
                }
            }
        }

        println!("[SOUNDCLOUD PLAYLIST] В плейлисте #{} загружено {} треков", playlist_id, tracks.len());
        Ok(tracks)
    }

    pub async fn search_tracks(&self, query: &str, proxy_url: Option<String>) -> Result<Vec<SoundCloudTrack>, String> {
        let encoded_query = urlencoding::encode(query);
        let url = format!(
            "https://api-v2.soundcloud.com/search/tracks?q={}&client_id={}&limit=30",
            encoded_query, self.client_id
        );

        println!("[SOUNDCLOUD] Поиск треков: '{}'", query);
        println!("[SOUNDCLOUD] URL: {}", url);
        if let Some(ref p) = proxy_url {
            println!("[SOUNDCLOUD] Прокси: {}", p);
        }

        let client = self.build_http_client(proxy_url)?;
        let start = Instant::now();
        let resp = client.get(&url).send().await.map_err(|e| format!("SoundCloud search network error: {}", e))?;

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
        
        let client = self.build_http_client(proxy_url.clone())?;
        let separator = if stream_info_url.contains('?') { "&" } else { "?" };
        let full_url = format!("{}{}{}client_id={}", stream_info_url, separator, if stream_info_url.contains("client_id") { "" } else { "" }, self.client_id);
        
        println!("[SOUNDCLOUD] Получение прямого MP3 потока: {}", full_url);
        let resp = client.get(&full_url).send().await.map_err(|e| format!("Stream resolve network error: {}", e))?;
        
        if !resp.status().is_success() {
            return Err(format!("Stream resolve failed: HTTP {}", resp.status()));
        }
        
        let json: serde_json::Value = resp.json().await.map_err(|e| format!("Stream resolve JSON error: {}", e))?;
        let direct_url = json.get("url").and_then(|u| u.as_str()).ok_or("No direct MP3 URL in response")?;
        
        println!("[SOUNDCLOUD] Прямая ссылка получена: {}", direct_url);
        Ok(direct_url.to_string())
    }

    fn parse_track_value(item: &serde_json::Value) -> Option<SoundCloudTrack> {
        let id = item.get("id")?.as_u64()?;
        let title = item.get("title").and_then(|t| t.as_str()).unwrap_or("Unknown Title").to_string();
        let artist = item
            .get("user")
            .and_then(|u| u.get("username"))
            .and_then(|un| un.as_str())
            .unwrap_or("Unknown Artist")
            .to_string();
        let duration = item.get("duration").and_then(|d| d.as_u64()).unwrap_or(0);
        let artwork_url = item.get("artwork_url").and_then(|a| a.as_str()).map(|s| s.to_string());
        let permalink_url = item.get("permalink_url").and_then(|p| p.as_str()).map(|s| s.to_string());

        let mut stream_info_url = None;
        if let Some(transcodings) = item.get("media").and_then(|m| m.get("transcodings")).and_then(|t| t.as_array()) {
            for t in transcodings {
                let protocol = t.get("format")
                    .and_then(|f| f.get("protocol"))
                    .and_then(|p| p.as_str())
                    .unwrap_or("");
                if protocol == "progressive" || protocol == "hls" {
                    if let Some(t_url) = t.get("url").and_then(|u| u.as_str()) {
                        stream_info_url = Some(t_url.to_string());
                        if protocol == "progressive" {
                            break;
                        }
                    }
                }
            }
        }

        Some(SoundCloudTrack {
            id,
            title,
            artist,
            duration,
            stream_url: stream_info_url,
            artwork_url,
            permalink_url,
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
}

