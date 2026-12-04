#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
mod paths;
mod soundcloud;
mod audio_cache;
mod config;
mod lyrics;

use lyrics::{fetch_lyrics, search_lyrics_variants, LyricsData, LyricsState, LyricsVariant};

use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, row, scrollable, slider, text, text_input, Space,
};
use iced::{Alignment, Element, Length, Point, Subscription, Task, Theme};
use audio::player::AudioPlayer;
use soundcloud::{SoundCloudClient, SoundCloudTrack, SoundCloudPlaylist, SoundCloudUserProfile, BrowserAuthSession};
use audio_cache::AudioCache;
use config::{AppConfig, AppLanguage, RepeatMode};
use std::sync::Arc;
use bytes::Bytes;
use std::time::{Duration, Instant};

pub fn main() -> iced::Result {
    env_logger::init();
    println!("============================================================");
    println!("🧈 [Butter SoundCloud] Native Desktop Player");
    println!("🌐 [SoundCloud Native Sync & High-Speed Audio Caching]");
    println!("============================================================");
    
    iced::application(
        App::boot,
        App::update,
        App::view,
    )
    .subscription(App::subscription)
    .theme(App::theme)
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Search,
    Playlists,
    Likes,
    Profile,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    Default,
    Title,
    Artist,
    Duration,
}

impl SortMode {
    pub const ALL: [SortMode; 4] = [
        SortMode::Default,
        SortMode::Duration,
        SortMode::Title,
        SortMode::Artist,
    ];

    pub fn label(self, lang: AppLanguage) -> &'static str {
        match (self, lang) {
            (SortMode::Default, AppLanguage::Russian) => "По умолчанию (SoundCloud)",
            (SortMode::Default, AppLanguage::English) => "Default (SoundCloud)",
            (SortMode::Title, AppLanguage::Russian) => "По названию трека",
            (SortMode::Title, AppLanguage::English) => "By Track Title",
            (SortMode::Artist, AppLanguage::Russian) => "По исполнителю",
            (SortMode::Artist, AppLanguage::English) => "By Artist",
            (SortMode::Duration, AppLanguage::Russian) => "По длительности",
            (SortMode::Duration, AppLanguage::English) => "By Duration",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalizedSortMode {
    pub mode: SortMode,
    pub lang: AppLanguage,
}

impl std::fmt::Display for LocalizedSortMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.mode.label(self.lang))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

impl SortDirection {
    pub fn toggle(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }

    pub fn label(self, lang: AppLanguage) -> &'static str {
        match (self, lang) {
            (SortDirection::Ascending, AppLanguage::Russian) => "⬇ Сверху вниз",
            (SortDirection::Ascending, AppLanguage::English) => "⬇ Ascending",
            (SortDirection::Descending, AppLanguage::Russian) => "⬆ Снизу вверх",
            (SortDirection::Descending, AppLanguage::English) => "⬆ Descending",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveQueueSource {
    Playlist,
    Likes,
    Search,
}

#[derive(Debug, Clone)]
pub struct PlayingTrackInfo {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duration_secs: f32,
    pub raw_track: SoundCloudTrack,
}

#[derive(Debug, Clone)]
pub enum TrackContextSource {
    Playlist { playlist_idx: usize, is_owner: bool, track_idx: usize },
    Likes { track_idx: usize },
    Search,
}

#[derive(Debug, Clone)]
pub struct ContextMenuState {
    pub track: SoundCloudTrack,
    pub source: TrackContextSource,
    pub position: Point,
    pub show_add_menu: bool,
}

struct App {
    config: AppConfig,
    player: Arc<AudioPlayer>,
    soundcloud: Arc<SoundCloudClient>,
    audio_cache: Arc<AudioCache>,
    
    current_tab: NavTab,
    
    user_id: String,
    oauth_token: String,
    browser_session: BrowserAuthSession,
    profile: Option<SoundCloudUserProfile>,
    user_playlists: Vec<SoundCloudPlaylist>,
    user_likes: Vec<SoundCloudTrack>,
    is_syncing: bool,
    
    selected_playlist_idx: Option<usize>,
    playlist_tracks: Vec<SoundCloudTrack>,
    is_loading_playlist: bool,
    
    search_query: String,
    is_searching: bool,
    search_results: Vec<SoundCloudTrack>,
    
    sort_mode: SortMode,
    sort_direction: SortDirection,
    
    cursor_pos: Point,
    context_menu: Option<ContextMenuState>,
    
    current_track: Option<PlayingTrackInfo>,
    active_queue_source: Option<ActiveQueueSource>,
    is_playing: bool,
    is_loading: bool,
    volume: f32,
    playback_status: String,
    repeat_mode: RepeatMode,
    shuffle_mode: bool,
    
    current_pos_secs: f32,
    
    language: AppLanguage,
    proxy_enabled: bool,
    proxy_url: String,
    settings_saved_msg: Option<String>,

    show_lyrics: bool,
    show_lyrics_settings: bool,
    lyrics_search_query: String,
    is_searching_lyrics: bool,
    is_generating_ai_lyrics: bool,
    ai_lyrics_status: Option<String>,
    lyrics_state: LyricsState,
    lyrics_cache: std::collections::HashMap<String, LyricsData>,
    active_lyrics_line: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum Message {
    TabSelected(NavTab),
    
    LanguageChanged(AppLanguage),
    SyncAccount,
    ProfileLoaded(Result<SoundCloudUserProfile, String>),
    PlaylistsLoaded(Result<Vec<SoundCloudPlaylist>, String>),
    LikesLoaded(Result<Vec<SoundCloudTrack>, String>),
    
    SelectPlaylist(usize),
    BackToPlaylists,
    PlaylistTracksLoaded(Result<Vec<SoundCloudTrack>, String>),
    MoveTrack(usize, isize),
    OpenPermalink(String),
    
    SortModeChanged(SortMode),
    ToggleSortDirection,
    
    SearchInputChanged(String),
    SubmitSearch,
    SearchResultsReceived(Result<Vec<SoundCloudTrack>, String>),
    
    CursorMoved(Point),
    OpenTrackContextMenu(SoundCloudTrack, TrackContextSource),
    CloseContextMenu,
    ToggleAddSubmenu,
    ContextMenuLikeTrack(SoundCloudTrack),
    ContextMenuUnlikeTrack(SoundCloudTrack, TrackContextSource),
    ContextMenuAddToPlaylist(SoundCloudTrack, usize),
    ContextMenuRemoveFromPlaylist(usize),
    ContextMenuImportTrack(SoundCloudTrack),
    ContextMenuRemoveImport(SoundCloudTrack),
    TrackImported(Result<(SoundCloudTrack, Bytes, Option<u64>, String), String>),
    ToggleTrackLike(SoundCloudTrack),
    CurrentTrackLikeToggled,
    TrackLikeToggled(Result<(u64, bool), String>),
    
    PlayTrackFrom(SoundCloudTrack, ActiveQueueSource),
    TrackDownloaded(Result<(PlayingTrackInfo, Bytes), String>),
    TogglePlayPause,
    NextTrack,
    PreviousTrack,
    VolumeChanged(f32),
    CycleRepeatMode,
    ToggleShuffle,
    SeekPosition(f32),
    Tick,

    ToggleLyrics,
    CloseLyrics,
    ReloadLyrics,
    ToggleLyricsSettings,
    SelectLyricsVariant(usize),
    LyricsSearchInputChanged(String),
    SubmitLyricsSearch,
    LyricsSearchResultsReceived(Result<Vec<LyricsVariant>, String>),
    OpenLyricsFileDialog,
    LyricsFileImported(Result<LyricsVariant, String>),
    GenerateAiLyrics,
    AiLyricsGenerated(Result<LyricsVariant, String>),
    LyricsLoaded(Result<LyricsData, String>),
    Noop,
    
    UserIdChanged(String),
    OAuthTokenChanged(String),
    ProxyToggled(bool),
    ProxyUrlChanged(String),
    SaveSettings,
    ClearCache,
    SyncBrowserAuth,
}

impl Default for App {
    fn default() -> Self {
        println!("[AUDIO INIT] Инициализация rodio...");
        let player = match AudioPlayer::new() {
            Ok(p) => {
                println!("[AUDIO INIT] Аудио-движок запущен!");
                Arc::new(p)
            }
            Err(e) => {
                eprintln!("[AUDIO INIT ОШИБКА] {}", e);
                Arc::new(AudioPlayer::new().unwrap_or_else(|_| panic!("Failed audio init")))
            }
        };

        let soundcloud = Arc::new(SoundCloudClient::new());
        let audio_cache = Arc::new(AudioCache::new());
        let config = AppConfig::load();
        
        let browser_session = SoundCloudClient::extract_browser_session();
        let user_id = if !config.user_id.trim().is_empty() {
            config.user_id.clone()
        } else {
            "1343604030".to_string()
        };
        let oauth_token = if !config.oauth_token.trim().is_empty() {
            config.oauth_token.clone()
        } else {
            browser_session.oauth_token.clone().unwrap_or_default()
        };

        player.set_volume(config.volume);

        Self {
            config: config.clone(),
            player,
            soundcloud,
            audio_cache,
            current_tab: NavTab::Playlists,
            language: config.language,
            user_id,
            oauth_token,
            browser_session,
            profile: None,
            user_playlists: Vec::new(),
            user_likes: Vec::new(),
            is_syncing: false,
            selected_playlist_idx: None,
            playlist_tracks: Vec::new(),
            is_loading_playlist: false,
            search_query: String::new(),
            is_searching: false,
            search_results: Vec::new(),
            sort_mode: SortMode::Default,
            sort_direction: SortDirection::Ascending,
            cursor_pos: Point::ORIGIN,
            context_menu: None,
            current_track: None,
            active_queue_source: None,
            is_playing: false,
            is_loading: false,
            volume: config.volume,
            playback_status: "Ожидание выбора трека".to_string(),
            repeat_mode: config.repeat_mode,
            shuffle_mode: config.shuffle_mode,
            current_pos_secs: 0.0,
            proxy_enabled: config.proxy_enabled,
            proxy_url: config.proxy_url,
            settings_saved_msg: None,
            show_lyrics: false,
            show_lyrics_settings: false,
            lyrics_search_query: String::new(),
            is_searching_lyrics: false,
            is_generating_ai_lyrics: false,
            ai_lyrics_status: None,
            lyrics_state: LyricsState::None,
            lyrics_cache: std::collections::HashMap::new(),
            active_lyrics_line: None,
        }
    }
}

impl App {
    fn theme(&self) -> Theme {
        Theme::Dark
    }

    fn subscription(&self) -> Subscription<Message> {
        let tick = iced::time::every(Duration::from_millis(250)).map(|_| Message::Tick);
        let mouse = iced::event::listen_with(|event, _status, _window| {
            if let iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) = event {
                Some(Message::CursorMoved(position))
            } else {
                None
            }
        });
        Subscription::batch([tick, mouse])
    }

    fn boot() -> (App, Task<Message>) {
        let app = App::default();
        let user_id = app.user_id.clone();
        let client = app.soundcloud.clone();
        let proxy = if app.proxy_enabled { Some(app.proxy_url.clone()) } else { None };
        let oauth = if !app.oauth_token.trim().is_empty() { Some(app.oauth_token.clone()) } else { None };

        println!("[BOOT] Автозагрузка плейлистов и профиля SoundCloud (ID: {})...", user_id);

        let t_profile = {
            let c = client.clone();
            let u = user_id.clone();
            let p = proxy.clone();
            let tok = oauth.clone();
            Task::perform(async move {
                if let Some(token) = tok {
                    if let Ok(me) = c.fetch_me(&token, p.clone()).await {
                        return Ok(me);
                    }
                }
                c.fetch_user_profile(&u, p).await
            }, Message::ProfileLoaded)
        };

        let t_playlists = {
            let c = client.clone();
            let u = user_id.clone();
            let p = proxy.clone();
            Task::perform(async move { c.fetch_user_playlists(&u, p).await }, Message::PlaylistsLoaded)
        };

        let t_likes = {
            let c = client.clone();
            let u = user_id.clone();
            let p = proxy.clone();
            Task::perform(async move { c.fetch_user_likes(&u, p).await }, Message::LikesLoaded)
        };

        let t_search = {
            let c = client.clone();
            let q = app.search_query.clone();
            let p = proxy.clone();
            Task::perform(async move { c.search_tracks(&q, p).await }, Message::SearchResultsReceived)
        };

        let combined = Task::batch([t_profile, t_playlists, t_likes, t_search]);
        (app, combined)
    }

    fn get_active_track_queue(&self) -> Vec<SoundCloudTrack> {
        let raw = match self.active_queue_source {
            Some(ActiveQueueSource::Playlist) => self.playlist_tracks.clone(),
            Some(ActiveQueueSource::Likes) => self.user_likes.clone(),
            Some(ActiveQueueSource::Search) => self.search_results.clone(),
            None => {
                if !self.playlist_tracks.is_empty() {
                    self.playlist_tracks.clone()
                } else if !self.user_likes.is_empty() {
                    self.user_likes.clone()
                } else {
                    self.search_results.clone()
                }
            }
        };
        self.apply_sorting(&raw)
    }

    fn apply_imported_overrides(&self, tracks: &mut [SoundCloudTrack]) {
        for t in tracks.iter_mut() {
            let id_str = t.id.to_string();
            if self.audio_cache.is_imported(&id_str) {
                if let Some(dur) = self.audio_cache.get_imported_duration(&id_str) {
                    t.duration = dur;
                }
                t.is_snipped = false;
            }
        }
    }

    fn apply_sorting(&self, tracks: &[SoundCloudTrack]) -> Vec<SoundCloudTrack> {
        let mut sorted = tracks.to_vec();
        match self.sort_mode {
            SortMode::Default => {}
            SortMode::Duration => {
                sorted.sort_by_key(|t| t.duration);
            }
            SortMode::Title => {
                sorted.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
            }
            SortMode::Artist => {
                sorted.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()));
            }
        }
        if self.sort_direction == SortDirection::Descending {
            sorted.reverse();
        }
        sorted
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::TabSelected(tab) => {
                println!("[UI ACTION] Переход на вкладку: {:?}", tab);
                self.current_tab = tab;
                self.settings_saved_msg = None;
            }
            Message::SyncAccount => {
                self.is_syncing = true;
                let user_id = self.user_id.clone();
                let client = self.soundcloud.clone();
                let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                let oauth = if !self.oauth_token.trim().is_empty() { Some(self.oauth_token.clone()) } else { None };

                println!("[SYNC] Синхронизация аккаунта SoundCloud (ID: {})...", user_id);

                let t_profile = {
                    let c = client.clone();
                    let u = user_id.clone();
                    let p = proxy.clone();
                    let tok = oauth.clone();
                    Task::perform(async move {
                        if let Some(token) = tok {
                            if let Ok(me) = c.fetch_me(&token, p.clone()).await {
                                return Ok(me);
                            }
                        }
                        c.fetch_user_profile(&u, p).await
                    }, Message::ProfileLoaded)
                };

                let t_playlists = {
                    let c = client.clone();
                    let u = user_id.clone();
                    let p = proxy.clone();
                    Task::perform(async move { c.fetch_user_playlists(&u, p).await }, Message::PlaylistsLoaded)
                };

                let t_likes = {
                    let c = client.clone();
                    let u = user_id.clone();
                    let p = proxy.clone();
                    Task::perform(async move { c.fetch_user_likes(&u, p).await }, Message::LikesLoaded)
                };

                return Task::batch([t_profile, t_playlists, t_likes]);
            }
            Message::ProfileLoaded(Ok(profile)) => {
                self.is_syncing = false;
                println!("[SYNC SUCCESS] Профиль: {} (ID: {}, Likes: {}, Playlists: {})", profile.username, profile.id, profile.likes_count, profile.playlist_likes_count);
                if profile.id != 0 && self.user_id != profile.id.to_string() {
                    self.user_id = profile.id.to_string();
                    self.config.user_id = self.user_id.clone();
                    let _ = self.config.save();
                }
                self.profile = Some(profile);
            }
            Message::ProfileLoaded(Err(e)) => {
                self.is_syncing = false;
                eprintln!("[SYNC ERROR] Ошибка профиля: {}", e);
            }
            Message::PlaylistsLoaded(Ok(mut playlists)) => {
                self.is_syncing = false;
                println!("[SYNC SUCCESS] Загружено {} плейлистов с SoundCloud", playlists.len());
                for pl in &mut playlists {
                    self.apply_imported_overrides(&mut pl.tracks);
                }
                self.user_playlists = playlists;
            }
            Message::PlaylistsLoaded(Err(e)) => {
                self.is_syncing = false;
                eprintln!("[SYNC ERROR] Ошибка плейлистов: {}", e);
            }
            Message::LikesLoaded(Ok(mut likes)) => {
                self.is_syncing = false;
                println!("[SYNC SUCCESS] Загружено {} лайков с SoundCloud", likes.len());
                self.apply_imported_overrides(&mut likes);
                self.user_likes = likes;
            }
            Message::LikesLoaded(Err(e)) => {
                self.is_syncing = false;
                eprintln!("[SYNC ERROR] Ошибка лайков: {}", e);
            }
            Message::SelectPlaylist(idx) => {
                if let Some(pl) = self.user_playlists.get(idx).cloned() {
                    self.selected_playlist_idx = Some(idx);
                    self.is_loading_playlist = true;
                    self.playlist_tracks.clear();
                    println!("[PLAYLIST OPEN] Открытие плейлиста '{}' (ID: {})", pl.title, pl.id);
                    
                    let client = self.soundcloud.clone();
                    let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                    let pl_id = pl.id;

                    return Task::perform(
                        async move { client.fetch_playlist_tracks(pl_id, proxy).await },
                        Message::PlaylistTracksLoaded,
                    );
                }
            }
            Message::BackToPlaylists => {
                self.selected_playlist_idx = None;
                self.playlist_tracks.clear();
            }
            Message::PlaylistTracksLoaded(Ok(mut tracks)) => {
                self.is_loading_playlist = false;
                println!("[PLAYLIST READY] Загружено {} треков плейлиста", tracks.len());
                self.apply_imported_overrides(&mut tracks);
                self.playlist_tracks = tracks;
            }
            Message::PlaylistTracksLoaded(Err(e)) => {
                self.is_loading_playlist = false;
                eprintln!("[PLAYLIST ERROR] {}", e);
            }
            Message::MoveTrack(idx, delta) => {
                if self.sort_mode == SortMode::Default {
                    let new_idx = idx as isize + delta;
                    if new_idx >= 0 && (new_idx as usize) < self.playlist_tracks.len() {
                        let target = new_idx as usize;
                        self.playlist_tracks.swap(idx, target);
                        println!("[QUEUE] Перемещен трек с позиции {} на {}", idx + 1, target + 1);
                    }
                }
            }
            Message::OpenPermalink(url) => {
                self.context_menu = None;
                println!("[BROWSER OPEN] Открытие ссылки: {}", url);
                paths::open_url(&url);
            }
            Message::CursorMoved(pos) => {
                self.cursor_pos = pos;
            }
            Message::OpenTrackContextMenu(track, source) => {
                println!("[CONTEXT MENU] Открыто меню для '{}' (поз: {:?})", track.title, self.cursor_pos);
                self.context_menu = Some(ContextMenuState {
                    track,
                    source,
                    position: self.cursor_pos,
                    show_add_menu: false,
                });
            }
            Message::CloseContextMenu => {
                self.context_menu = None;
            }
            Message::ToggleAddSubmenu => {
                if let Some(ref mut menu) = self.context_menu {
                    menu.show_add_menu = !menu.show_add_menu;
                }
            }
            Message::ToggleTrackLike(track) => {
                let is_in_likes = self.user_likes.iter().any(|t| t.id == track.id);
                if is_in_likes {
                    return self.update(Message::ContextMenuUnlikeTrack(track, TrackContextSource::Likes { track_idx: 0 }));
                } else {
                    return self.update(Message::ContextMenuLikeTrack(track));
                }
            }
            Message::CurrentTrackLikeToggled => {
                if let Some(ref cur) = self.current_track {
                    return self.update(Message::ToggleTrackLike(cur.raw_track.clone()));
                }
            }
            Message::ContextMenuLikeTrack(track) => {
                self.context_menu = None;
                let track_id = track.id;
                let user_id = self.user_id.clone();
                let client = self.soundcloud.clone();
                let oauth = if !self.oauth_token.trim().is_empty() { Some(self.oauth_token.clone()) } else { None };
                let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };

                if !self.user_likes.iter().any(|t| t.id == track_id) {
                    self.user_likes.insert(0, track.clone());
                }
                self.playback_status = format!("Добавление трека '{}' в Любимые...", track.title);

                return Task::perform(
                    async move {
                        client.like_track_remote(&user_id, track_id, oauth.as_deref(), proxy).await
                            .map(|_| (track_id, true))
                    },
                    Message::TrackLikeToggled,
                );
            }
            Message::ContextMenuUnlikeTrack(track, _) => {
                self.context_menu = None;
                let track_id = track.id;
                let user_id = self.user_id.clone();
                let client = self.soundcloud.clone();
                let oauth = if !self.oauth_token.trim().is_empty() { Some(self.oauth_token.clone()) } else { None };
                let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };

                self.user_likes.retain(|t| t.id != track_id);
                self.playback_status = format!("Удаление трека '{}' из Любимых...", track.title);

                return Task::perform(
                    async move {
                        client.unlike_track_remote(&user_id, track_id, oauth.as_deref(), proxy).await
                            .map(|_| (track_id, false))
                    },
                    Message::TrackLikeToggled,
                );
            }
            Message::ContextMenuAddToPlaylist(track, p_idx) => {
                self.context_menu = None;
                if let Some(pl) = self.user_playlists.get_mut(p_idx) {
                    pl.tracks.push(track.clone());
                    pl.track_count = pl.tracks.len();
                    self.playback_status = format!("Трек '{}' добавлен в плейлист '{}'", track.title, pl.title);
                    if self.selected_playlist_idx == Some(p_idx) {
                        self.playlist_tracks.push(track);
                    }
                }
            }
            Message::ContextMenuRemoveFromPlaylist(track_idx) => {
                self.context_menu = None;
                if track_idx < self.playlist_tracks.len() {
                    let removed = self.playlist_tracks.remove(track_idx);
                    self.playback_status = format!("Трек '{}' удален из плейлиста", removed.title);
                    if let Some(p_idx) = self.selected_playlist_idx {
                        if let Some(pl) = self.user_playlists.get_mut(p_idx) {
                            if track_idx < pl.tracks.len() {
                                pl.tracks.remove(track_idx);
                            }
                            pl.track_count = self.playlist_tracks.len();
                        }
                    }
                }
            }
            Message::ContextMenuImportTrack(track) => {
                self.context_menu = None;
                self.playback_status = format!("Выбор файла для замены трека '{}'...", track.title);
                return Task::perform(
                    pick_and_import_track(track),
                    Message::TrackImported,
                );
            }
            Message::ContextMenuRemoveImport(track) => {
                self.context_menu = None;
                let track_id_str = track.id.to_string();
                self.audio_cache.remove_imported(&track_id_str);
                self.playback_status = format!("Локальная замена для '{}' удалена", track.title);
            }
            Message::TrackImported(Ok((track, bytes, duration_ms, filename))) => {
                let track_id_str = track.id.to_string();
                self.audio_cache.save_imported(&track_id_str, &bytes, duration_ms, &filename);

                let dur_to_set = duration_ms
                    .or_else(|| self.audio_cache.get_imported_duration(&track_id_str))
                    .unwrap_or(track.duration);

                for t in &mut self.playlist_tracks {
                    if t.id == track.id {
                        t.duration = dur_to_set;
                        t.is_snipped = false;
                    }
                }
                for t in &mut self.user_likes {
                    if t.id == track.id {
                        t.duration = dur_to_set;
                        t.is_snipped = false;
                    }
                }
                for t in &mut self.search_results {
                    if t.id == track.id {
                        t.duration = dur_to_set;
                        t.is_snipped = false;
                    }
                }

                println!("[IMPORT SUCCESS] Трек '{}' (ID: {}) заменен на '{}' ({} байт)", track.title, track.id, filename, bytes.len());
                self.playback_status = format!("✔ Трек '{}' успешно заменен на '{}'!", track.title, filename);

                let mut play_track = track.clone();
                play_track.duration = dur_to_set;
                play_track.is_snipped = false;
                let source = self.active_queue_source.unwrap_or(ActiveQueueSource::Playlist);
                return self.update(Message::PlayTrackFrom(play_track, source));
            }
            Message::TrackImported(Err(e)) => {
                if e != "Выбор файла отменен" {
                    eprintln!("[IMPORT ERROR] {}", e);
                    self.playback_status = format!("Ошибка импорта: {}", e);
                } else {
                    self.playback_status = "Выбор файла отменен".to_string();
                }
            }
            Message::TrackLikeToggled(Ok((track_id, is_liked))) => {
                if is_liked {
                    println!("[SOUNDCLOUD] ✔ Трек #{} успешно синхронизирован с SoundCloud", track_id);
                    self.playback_status = "✔ Трек добавлен в Любимые на SoundCloud!".to_string();
                } else {
                    println!("[SOUNDCLOUD] ✔ Трек #{} удален из SoundCloud", track_id);
                    self.playback_status = "✔ Трек удален из Любимых на SoundCloud".to_string();
                }
            }
            Message::TrackLikeToggled(Err(e)) => {
                eprintln!("[SOUNDCLOUD ERROR] Ошибка синхронизации с SoundCloud: {}", e);
                if e.contains("403") || e.contains("DataDome") {
                    self.playback_status = "⚠️ DataDome: откройте soundcloud.com в браузере для обновления сессии".to_string();
                } else {
                    self.playback_status = format!("Ошибка синхронизации: {}", e);
                }
            }
            Message::SortModeChanged(mode) => {
                self.sort_mode = mode;
            }
            Message::ToggleSortDirection => {
                self.sort_direction = self.sort_direction.toggle();
            }
            Message::SearchInputChanged(q) => {
                self.search_query = q;
            }
            Message::SubmitSearch => {
                let q = self.search_query.trim().to_string();
                if !q.is_empty() {
                    self.is_searching = true;
                    println!("[SEARCH START] Ищу на SoundCloud: '{}'", q);
                    let client = self.soundcloud.clone();
                    let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                    
                    return Task::perform(
                        async move { client.search_tracks(&q, proxy).await },
                        Message::SearchResultsReceived,
                    );
                }
            }
            Message::SearchResultsReceived(Ok(mut results)) => {
                self.is_searching = false;
                println!("[SEARCH SUCCESS] Получено {} треков с SoundCloud", results.len());
                self.apply_imported_overrides(&mut results);
                self.search_results = results;
            }
            Message::SearchResultsReceived(Err(e)) => {
                self.is_searching = false;
                eprintln!("[SEARCH ERROR] {}", e);
                self.playback_status = format!("Ошибка поиска: {}", e);
            }
            Message::PlayTrackFrom(mut track, source) => {
                self.active_queue_source = Some(source);
                let track_id_str = track.id.to_string();
                let is_imported = self.audio_cache.is_imported(&track_id_str);
                if is_imported {
                    if let Some(dur) = self.audio_cache.get_imported_duration(&track_id_str) {
                        track.duration = dur;
                    }
                    track.is_snipped = false;
                }
                let duration_secs = (track.duration as f32) / 1000.0;
                
                let track_info = PlayingTrackInfo {
                    id: track_id_str,
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    duration_secs,
                    raw_track: track.clone(),
                };

                self.current_track = Some(track_info.clone());
                self.current_pos_secs = 0.0;
                self.is_loading = true;
                
                let is_restricted = track.is_region_restricted();
                if is_restricted && !is_imported {
                    self.playback_status = format!("Регион-блок: скачивание полной версии '{}' через прокси...", track_info.title);
                } else {
                    self.playback_status = format!("Загрузка: {} - {}...", track_info.artist, track_info.title);
                }

                let client = self.soundcloud.clone();
                let cache = self.audio_cache.clone();
                let proxy_enabled = self.proxy_enabled;
                let proxy_url = self.proxy_url.clone();
                
                let configured_proxy = if proxy_enabled {
                    Some(proxy_url.clone())
                } else if !proxy_url.trim().is_empty() {
                    Some(proxy_url.clone())
                } else {
                    None
                };

                println!("[TRACK PLAY] Воспроизведение трека: '{}' (ID: {}, Заменен: {}, Регион-блок: {})", track_info.title, track_info.id, is_imported, is_restricted);

                return Task::perform(
                    async move {
                        // 1. Проверяем кэш
                        if let Some(cached_bytes) = cache.get_cached(&track_info.id) {
                            if !is_imported && is_restricted && configured_proxy.is_some() && cache.is_cached_short(&track_info.id) {
                                println!("[CACHE BYPASS] Трек '{}' в кэше — 30-секундный сниппет. Пробуем скачать полную версию...", track_info.title);
                            } else {
                                let mut final_info = track_info.clone();
                                if let Some(imported_dur) = cache.get_imported_duration(&track_info.id) {
                                    final_info.duration_secs = (imported_dur as f32) / 1000.0;
                                }
                                println!("[CACHE HIT] ✔ Трек '{}' загружен из кэша (0 мс, {} байт)", final_info.title, cached_bytes.len());
                                return Ok((final_info, cached_bytes));
                            }
                        }

                        // 2. Обработка регионального ограничения (30 сек)
                        let mut active_track = track.clone();
                        let mut used_proxy = if proxy_enabled { Some(proxy_url.clone()) } else { None };

                        if is_restricted {
                            println!("[REGION BYPASS] Трек '{}' ограничен в регионе (30 сек)!", track.title);
                            if let Some(ref p_url) = configured_proxy {
                                println!("[REGION BYPASS] Попытка получить полную версию через прокси {}...", p_url);
                                match client.fetch_track_details(track.id, Some(p_url.clone())).await {
                                    Ok(full) => {
                                        println!("[REGION BYPASS] ✔ Получены данные трека: длительность {} сек (было {} сек)", full.duration / 1000, track.duration / 1000);
                                        if full.duration > 35_000 || !full.is_region_restricted() {
                                            active_track = full;
                                            used_proxy = Some(p_url.clone());
                                        }
                                    }
                                    Err(e) => {
                                        eprintln!("[REGION BYPASS ВНИМАНИЕ] Ошибка получения через прокси: {}. Попытка воспроизведения превью.", e);
                                    }
                                }
                            }
                        }

                        // 3. Получение ссылки на поток
                        let stream_url = match client.get_stream_url(&active_track, used_proxy.clone()).await {
                            Ok(url) => url,
                            Err(e) => {
                                if used_proxy.is_some() && is_restricted {
                                    println!("[STREAM RETRY] Попытка получить превью без прокси...");
                                    client.get_stream_url(&track, None).await?
                                } else {
                                    return Err(e);
                                }
                            }
                        };

                        // 4. Скачивание аудио
                        let mut updated_info = track_info.clone();
                        updated_info.duration_secs = (active_track.duration as f32) / 1000.0;
                        updated_info.raw_track = active_track.clone();

                        let (final_info, bytes) = download_audio_bytes(stream_url, updated_info, used_proxy).await?;
                        
                        // 5. Сохранение в кэш
                        cache.save_to_cache(&final_info.id, &bytes);
                        println!("[CACHE SAVE] ✔ Трек '{}' ({} байт, {:.1} сек) сохранен в кэш", final_info.title, bytes.len(), final_info.duration_secs);
                        
                        Ok((final_info, bytes))
                    },
                    Message::TrackDownloaded,
                );
            }
            Message::TrackDownloaded(Ok((mut info, bytes))) => {
                self.is_loading = false;
                match self.player.play_bytes(bytes) {
                    Ok(actual_duration) => {
                        let actual_secs = actual_duration.as_secs_f32();
                        if actual_secs > 0.0 {
                            info.duration_secs = actual_secs;
                        }
                        println!("[AUDIO SUCCESS] Декодировано для '{}' (длительность: {:.1} сек)", info.title, info.duration_secs);
                        self.current_track = Some(info.clone());
                        println!("[AUDIO ENGINE] Воспроизведение запущено: {} - {}", info.artist, info.title);
                        self.is_playing = true;
                        self.player.set_volume(self.volume);
                        self.current_pos_secs = 0.0;
                        self.playback_status = format!("Играет: {} - {}", info.artist, info.title);

                        if self.show_lyrics {
                            let track_id = info.id.clone();
                            if let Some(cached) = self.lyrics_cache.get(&track_id) {
                                self.lyrics_state = LyricsState::Found(cached.clone());
                                self.active_lyrics_line = None;
                            } else if let Some(disk_lyrics) = LyricsData::load_from_disk(&track_id) {
                                self.lyrics_cache.insert(track_id, disk_lyrics.clone());
                                self.lyrics_state = LyricsState::Found(disk_lyrics);
                                self.active_lyrics_line = None;
                            } else {
                                self.lyrics_state = LyricsState::Loading {
                                    title: info.title.clone(),
                                    artist: info.artist.clone(),
                                };
                                self.active_lyrics_line = None;
                                let title = info.title.clone();
                                let artist = info.artist.clone();
                                let duration = Some(info.duration_secs);
                                let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                                return Task::perform(
                                    async move {
                                        fetch_lyrics(&title, &artist, duration, proxy).await
                                    },
                                    Message::LyricsLoaded,
                                );
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("[AUDIO ENGINE ERROR] {}", e);
                        self.playback_status = format!("Ошибка воспроизведения: {}", e);
                        self.is_playing = false;
                    }
                }
            }
            Message::TrackDownloaded(Err(e)) => {
                eprintln!("[STREAM ERROR] {}", e);
                self.is_loading = false;
                self.is_playing = false;
                self.playback_status = format!("Ошибка загрузки аудио: {}. (ПКМ -> Импортировать трек для замены)", e);
            }
            Message::TogglePlayPause => {
                if self.is_playing {
                    self.player.pause();
                    self.is_playing = false;
                    println!("[AUDIO ENGINE] Пауза");
                } else {
                    self.player.resume();
                    self.is_playing = true;
                    println!("[AUDIO ENGINE] Возобновление");
                }
            }
            Message::NextTrack => {
                let queue = self.get_active_track_queue();
                if queue.is_empty() { return Task::none(); }

                if let Some(ref cur) = self.current_track {
                    let cur_id = cur.id.parse::<u64>().unwrap_or(0);
                    let cur_idx = queue.iter().position(|t| t.id == cur_id).unwrap_or(0);
                    let next_idx = (cur_idx + 1) % queue.len();
                    let next_track = queue[next_idx].clone();
                    let source = self.active_queue_source.unwrap_or(ActiveQueueSource::Search);
                    return self.update(Message::PlayTrackFrom(next_track, source));
                } else if let Some(first) = queue.first().cloned() {
                    let source = self.active_queue_source.unwrap_or(ActiveQueueSource::Search);
                    return self.update(Message::PlayTrackFrom(first, source));
                }
            }
            Message::PreviousTrack => {
                if self.current_pos_secs > 3.0 {
                    let _ = self.player.replay_current();
                    self.current_pos_secs = 0.0;
                    self.is_playing = true;
                    return Task::none();
                }

                let queue = self.get_active_track_queue();
                if queue.is_empty() { return Task::none(); }

                if let Some(ref cur) = self.current_track {
                    let cur_id = cur.id.parse::<u64>().unwrap_or(0);
                    let cur_idx = queue.iter().position(|t| t.id == cur_id).unwrap_or(0);
                    let prev_idx = if cur_idx == 0 { queue.len() - 1 } else { cur_idx - 1 };
                    let prev_track = queue[prev_idx].clone();
                    let source = self.active_queue_source.unwrap_or(ActiveQueueSource::Search);
                    return self.update(Message::PlayTrackFrom(prev_track, source));
                }
            }
            Message::VolumeChanged(val) => {
                self.volume = val;
                self.player.set_volume(val);
                self.config.volume = val;
                let _ = self.config.save();
                println!("[AUDIO ENGINE] Громкость: {:.0}%", val * 100.0);
            }
            Message::CycleRepeatMode => {
                self.repeat_mode = self.repeat_mode.next();
                self.config.repeat_mode = self.repeat_mode;
                let _ = self.config.save();
                println!("[AUDIO MODE] Режим повтора: {:?}", self.repeat_mode);
            }
            Message::ToggleShuffle => {
                self.shuffle_mode = !self.shuffle_mode;
                self.config.shuffle_mode = self.shuffle_mode;
                let _ = self.config.save();
                println!("[AUDIO MODE] Перемешивание: {}", self.shuffle_mode);
            }
            Message::SeekPosition(val) => {
                self.current_pos_secs = val;
                let _ = self.player.seek_to(Duration::from_secs_f32(val));
            }
            Message::Tick => {
                if self.is_playing && !self.is_loading {
                    let pos = self.player.get_pos().as_secs_f32();
                    self.current_pos_secs = pos;

                    if let Some(ref cur) = self.current_track {
                        if (cur.duration_secs > 0.0 && pos >= cur.duration_secs) || (pos > 2.0 && self.player.is_empty()) {
                            match self.repeat_mode {
                                RepeatMode::One => {
                                    println!("[AUTO LOOP] Повтор 1 трека: '{}'", cur.title);
                                    let _ = self.player.replay_current();
                                    self.current_pos_secs = 0.0;
                                    self.is_playing = true;
                                }
                                RepeatMode::All => {
                                    println!("[AUTO QUEUE] Переход к следующему треку в очереди...");
                                    return self.update(Message::NextTrack);
                                }
                                RepeatMode::Off => {
                                    let queue = self.get_active_track_queue();
                                    let cur_id = cur.id.parse::<u64>().unwrap_or(0);
                                    let cur_idx = queue.iter().position(|t| t.id == cur_id).unwrap_or(0);
                                    if cur_idx + 1 < queue.len() {
                                        return self.update(Message::NextTrack);
                                    } else {
                                        self.is_playing = false;
                                        self.playback_status = "Очередь завершена".to_string();
                                    }
                                }
                            }
                        }
                    }

                    if self.show_lyrics && !self.show_lyrics_settings {
                        if let LyricsState::Found(ref data) = self.lyrics_state {
                            if data.is_synced() && !data.lines().is_empty() {
                                let lines = data.lines();
                                let active_idx = lines.iter().rposition(|l| l.time_secs <= self.current_pos_secs);
                                if active_idx != self.active_lyrics_line {
                                    self.active_lyrics_line = active_idx;
                                    if let Some(idx) = active_idx {
                                        let total = (lines.len() as f32).max(1.0);
                                        let target_offset = ((idx as f32 - 3.0) / total).clamp(0.0, 1.0);
                                        return iced::widget::operation::snap_to(
                                            iced::widget::Id::new("lyrics_scroll"),
                                            iced::widget::operation::RelativeOffset {
                                                x: None,
                                                y: Some(target_offset),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Message::ToggleLyrics => {
                self.show_lyrics = !self.show_lyrics;
                if self.show_lyrics {
                    if let Some(ref cur) = self.current_track {
                        let track_id = cur.id.clone();
                        if let Some(cached) = self.lyrics_cache.get(&track_id) {
                            self.lyrics_state = LyricsState::Found(cached.clone());
                            self.active_lyrics_line = None;
                        } else if let Some(disk_lyrics) = LyricsData::load_from_disk(&track_id) {
                            self.lyrics_cache.insert(track_id, disk_lyrics.clone());
                            self.lyrics_state = LyricsState::Found(disk_lyrics);
                            self.active_lyrics_line = None;
                        } else {
                            self.lyrics_state = LyricsState::Loading {
                                title: cur.title.clone(),
                                artist: cur.artist.clone(),
                            };
                            self.active_lyrics_line = None;
                            let title = cur.title.clone();
                            let artist = cur.artist.clone();
                            let duration = Some(cur.duration_secs);
                            let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                            return Task::perform(
                                async move {
                                    fetch_lyrics(&title, &artist, duration, proxy).await
                                },
                                Message::LyricsLoaded,
                            );
                        }
                    } else {
                        self.lyrics_state = LyricsState::None;
                    }
                }
            }
            Message::CloseLyrics => {
                self.show_lyrics = false;
            }
            Message::ReloadLyrics => {
                if let Some(ref cur) = self.current_track {
                    let track_id = cur.id.clone();
                    self.lyrics_cache.remove(&track_id);
                    LyricsData::delete_from_disk(&track_id);
                    self.lyrics_state = LyricsState::Loading {
                        title: cur.title.clone(),
                        artist: cur.artist.clone(),
                    };
                    self.active_lyrics_line = None;
                    let title = cur.title.clone();
                    let artist = cur.artist.clone();
                    let duration = Some(cur.duration_secs);
                    let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                    return Task::perform(
                        async move {
                            fetch_lyrics(&title, &artist, duration, proxy).await
                        },
                        Message::LyricsLoaded,
                    );
                }
            }
            Message::ToggleLyricsSettings => {
                self.show_lyrics_settings = !self.show_lyrics_settings;
                if self.show_lyrics_settings && self.lyrics_search_query.is_empty() {
                    if let Some(ref cur) = self.current_track {
                        self.lyrics_search_query = format!("{} {}", cur.artist, cur.title);
                    }
                }
            }
            Message::SelectLyricsVariant(idx) => {
                if let LyricsState::Found(ref mut data) = self.lyrics_state {
                    if idx < data.variants.len() {
                        data.current_variant_idx = idx;
                        self.active_lyrics_line = None;
                        self.show_lyrics_settings = false;
                        if let Some(ref cur) = self.current_track {
                            self.lyrics_cache.insert(cur.id.clone(), data.clone());
                            let _ = data.save_to_disk(&cur.id);
                        }
                    }
                }
            }
            Message::LyricsSearchInputChanged(q) => {
                self.lyrics_search_query = q;
            }
            Message::SubmitLyricsSearch => {
                let q = self.lyrics_search_query.trim().to_string();
                if !q.is_empty() {
                    self.is_searching_lyrics = true;
                    let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };
                    return Task::perform(
                        async move {
                            search_lyrics_variants(&q, proxy).await
                        },
                        Message::LyricsSearchResultsReceived,
                    );
                }
            }
            Message::LyricsSearchResultsReceived(res) => {
                self.is_searching_lyrics = false;
                match res {
                    Ok(new_vars) => {
                        if let LyricsState::Found(ref mut data) = self.lyrics_state {
                            for nv in new_vars {
                                let is_dup = data.variants.iter().any(|existing| {
                                    (nv.id.is_some() && existing.id == nv.id)
                                        || (existing.lines.len() == nv.lines.len()
                                            && existing.title.to_lowercase() == nv.title.to_lowercase()
                                            && existing.artist.to_lowercase() == nv.artist.to_lowercase())
                                });
                                if !is_dup {
                                    data.variants.push(nv);
                                }
                            }
                            if let Some(ref cur) = self.current_track {
                                self.lyrics_cache.insert(cur.id.clone(), data.clone());
                                let _ = data.save_to_disk(&cur.id);
                            }
                        } else if !new_vars.is_empty() {
                            let data = LyricsData::new(new_vars);
                            if let Some(ref cur) = self.current_track {
                                self.lyrics_cache.insert(cur.id.clone(), data.clone());
                                let _ = data.save_to_disk(&cur.id);
                            }
                            self.lyrics_state = LyricsState::Found(data);
                        }
                    }
                    Err(e) => {
                        eprintln!("[LYRICS SEARCH ERROR] {}", e);
                    }
                }
            }
            Message::OpenLyricsFileDialog => {
                return Task::perform(
                    async move {
                        let dialog = rfd::AsyncFileDialog::new()
                            .set_title("Выберите файл текста песни (.lrc или .txt)")
                            .add_filter("Файлы текстов (.lrc, .txt)", &["lrc", "txt"]);
                        if let Some(handle) = dialog.pick_file().await {
                            let name = handle.file_name();
                            let bytes = handle.read().await;
                            if let Ok(content) = String::from_utf8(bytes) {
                                lyrics::parse_imported_lyrics(&content, &name)
                            } else {
                                Err("Файл не в кодировке UTF-8".to_string())
                            }
                        } else {
                            Err("Выбор файла отменен".to_string())
                        }
                    },
                    Message::LyricsFileImported,
                );
            }
            Message::LyricsFileImported(res) => {
                match res {
                    Ok(var) => {
                        println!("[LYRICS IMPORT] Загружен файл текста: {}", var.title);
                        if let LyricsState::Found(ref mut data) = self.lyrics_state {
                            data.variants.insert(0, var);
                            data.current_variant_idx = 0;
                            self.active_lyrics_line = None;
                            self.show_lyrics_settings = false;
                            if let Some(ref cur) = self.current_track {
                                self.lyrics_cache.insert(cur.id.clone(), data.clone());
                                let _ = data.save_to_disk(&cur.id);
                            }
                        } else {
                            let data = LyricsData::new(vec![var]);
                            if let Some(ref cur) = self.current_track {
                                self.lyrics_cache.insert(cur.id.clone(), data.clone());
                                let _ = data.save_to_disk(&cur.id);
                            }
                            self.lyrics_state = LyricsState::Found(data);
                            self.active_lyrics_line = None;
                            self.show_lyrics_settings = false;
                        }
                    }
                    Err(e) => {
                        if e != "Выбор файла отменен" {
                            eprintln!("[LYRICS IMPORT ERROR] {}", e);
                        }
                    }
                }
            }
            Message::GenerateAiLyrics => {
                if let Some(ref cur) = self.current_track {
                    if let Some(audio_path) = self.audio_cache.get_audio_file_path(&cur.id) {
                        self.is_generating_ai_lyrics = true;
                        self.ai_lyrics_status = Some("🤖 ИИ распознаёт аудиозапись трека... Это может занять несколько секунд".to_string());
                        let title = cur.title.clone();
                        let artist = cur.artist.clone();
                        return Task::perform(
                            async move {
                                lyrics::generate_ai_lyrics(audio_path, title, artist).await
                            },
                            Message::AiLyricsGenerated,
                        );
                    } else {
                        self.ai_lyrics_status = Some("⚠️ Аудиофайл трека ещё не загружен в кэш. Дождитесь начала воспроизведения.".to_string());
                    }
                }
            }
            Message::AiLyricsGenerated(res) => {
                self.is_generating_ai_lyrics = false;
                match res {
                    Ok(var) => {
                        self.ai_lyrics_status = None;
                        println!("[AI LYRICS] Текст успешно сгенерирован ИИ: {}", var.title);
                        if let LyricsState::Found(ref mut data) = self.lyrics_state {
                            data.variants.insert(0, var);
                            data.current_variant_idx = 0;
                            self.active_lyrics_line = None;
                            self.show_lyrics_settings = false;
                            if let Some(ref cur) = self.current_track {
                                self.lyrics_cache.insert(cur.id.clone(), data.clone());
                                let _ = data.save_to_disk(&cur.id);
                            }
                        } else {
                            let data = LyricsData::new(vec![var]);
                            if let Some(ref cur) = self.current_track {
                                self.lyrics_cache.insert(cur.id.clone(), data.clone());
                                let _ = data.save_to_disk(&cur.id);
                            }
                            self.lyrics_state = LyricsState::Found(data);
                            self.active_lyrics_line = None;
                            self.show_lyrics_settings = false;
                        }
                    }
                    Err(e) => {
                        eprintln!("[AI LYRICS ERROR] {}", e);
                        self.ai_lyrics_status = Some(format!("Ошибка ИИ: {}", e));
                    }
                }
            }
            Message::LyricsLoaded(res) => {
                match res {
                    Ok(data) => {
                        if let Some(ref cur) = self.current_track {
                            self.lyrics_cache.insert(cur.id.clone(), data.clone());
                        }
                        self.lyrics_state = LyricsState::Found(data);
                        self.active_lyrics_line = None;
                    }
                    Err(e) => {
                        let (title, artist) = if let Some(ref cur) = self.current_track {
                            (cur.title.clone(), cur.artist.clone())
                        } else {
                            ("Неизвестный трек".to_string(), "".to_string())
                        };
                        self.lyrics_state = LyricsState::NotFound {
                            title,
                            artist,
                            error: e,
                        };
                    }
                }
            }
            Message::Noop => {}
            Message::LanguageChanged(lang) => {
                self.language = lang;
                self.config.language = lang;
                let _ = self.config.save();
            }
            Message::UserIdChanged(id) => {
                self.user_id = id;
            }
            Message::OAuthTokenChanged(tok) => {
                self.oauth_token = tok;
            }
            Message::ProxyToggled(enabled) => {
                self.proxy_enabled = enabled;
                self.config.proxy_enabled = enabled;
                let _ = self.config.save();
            }
            Message::ProxyUrlChanged(url) => {
                self.proxy_url = url;
            }
            Message::SaveSettings => {
                self.config.language = self.language;
                self.config.user_id = self.user_id.clone();
                self.config.oauth_token = self.oauth_token.clone();
                self.config.proxy_enabled = self.proxy_enabled;
                self.config.proxy_url = self.proxy_url.clone();
                self.config.volume = self.volume;
                self.config.repeat_mode = self.repeat_mode;
                self.config.shuffle_mode = self.shuffle_mode;
                if let Err(e) = self.config.save() {
                    eprintln!("[CONFIG SAVE ERROR] {}", e);
                }
                self.settings_saved_msg = Some("✔ Настройки успешно сохранены!".to_string());
                return self.update(Message::SyncAccount);
            }
            Message::ClearCache => {
                self.audio_cache.clear_cache();
                self.settings_saved_msg = Some("✔ Кэш треков очищен!".to_string());
                println!("[AUDIO CACHE] Кэш очищен!");
            }
            Message::SyncBrowserAuth => {
                let session = SoundCloudClient::extract_browser_session();
                if let Some(token) = &session.oauth_token {
                    self.oauth_token = token.clone();
                    self.config.oauth_token = token.clone();
                    let _ = self.config.save();
                }
                let msg = if session.has_datadome {
                    format!("✔ Синхронизировано из {}: OAuth токен и DataDome Bypass активны!", session.browser_name)
                } else if session.oauth_token.is_some() {
                    format!("✔ OAuth токен получен из {}, но DataDome кука отсутствует", session.browser_name)
                } else {
                    "Не удалось найти активную сессию SoundCloud в установленных браузерах".to_string()
                };
                self.browser_session = session;
                self.settings_saved_msg = Some(msg);
                return self.update(Message::SyncAccount);
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let main_content = match self.current_tab {
            NavTab::Search => self.view_search(),
            NavTab::Playlists => self.view_playlists(),
            NavTab::Likes => self.view_likes(),
            NavTab::Profile => self.view_profile(),
            NavTab::Settings => self.view_settings(),
        };

        let body = row![sidebar, main_content].spacing(0);
        let player_bar = self.view_player_bar();

        let base_layout = column![
            body,
            player_bar,
        ];

        let mut layers: Vec<Element<'_, Message>> = vec![base_layout.into()];

        if self.show_lyrics {
            layers.push(self.view_lyrics_modal());
        }

        if let Some(ref menu) = self.context_menu {
            let menu_widget = self.view_context_menu(menu);
            
            let pos_x = menu.position.x.max(10.0);
            let pos_y = menu.position.y.max(10.0);

            let overlay = mouse_area(
                container(
                    row![
                        Space::new().width(Length::Fixed(pos_x)),
                        column![
                            Space::new().height(Length::Fixed(pos_y)),
                            menu_widget,
                        ]
                    ]
                )
                .width(Length::Fill)
                .height(Length::Fill)
            )
            .on_press(Message::CloseContextMenu)
            .on_right_press(Message::CloseContextMenu);

            layers.push(overlay.into());
        }

        let content_stack = iced::widget::stack(layers);

        container(content_stack)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_lyrics_modal(&self) -> Element<'_, Message> {
        let (header_title, no_track_label, loading_label, not_found_label, retry_label) = match self.language {
            AppLanguage::Russian => (
                "🎤 Текст песни",
                "Сейчас никакой трек не играет",
                "Поиск текста песни...",
                "Текст для этого трека не найден",
                "Попробовать снова",
            ),
            AppLanguage::English => (
                "🎤 Lyrics",
                "No track is currently playing",
                "Searching lyrics...",
                "Lyrics not found for this track",
                "Try again",
            ),
        };

        let (track_title, track_artist) = if let Some(ref cur) = self.current_track {
            (cur.title.clone(), cur.artist.clone())
        } else {
            ("".to_string(), "".to_string())
        };

        let settings_btn_text = if self.show_lyrics_settings {
            match self.language {
                AppLanguage::Russian => "📜 Текст",
                AppLanguage::English => "📜 Lyrics",
            }
        } else {
            match self.language {
                AppLanguage::Russian => "⚙️ Сменить вариант текста",
                AppLanguage::English => "⚙️ Change lyrics version",
            }
        };

        let settings_btn = button(text(settings_btn_text).size(13))
            .style(if self.show_lyrics_settings { button::primary } else { button::secondary })
            .padding([4, 10])
            .on_press(Message::ToggleLyricsSettings);

        let close_btn = button(text("✕").size(15))
            .style(button::secondary)
            .padding([4, 10])
            .on_press(Message::CloseLyrics);

        let header_row = row![
            text(header_title).size(20),
            Space::new().width(Length::Fill),
            settings_btn,
            Space::new().width(Length::Fixed(8.0)),
            close_btn,
        ]
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let sub_info_opt = if let LyricsState::Found(ref data) = self.lyrics_state {
            if let Some(cur_var) = data.current() {
                let variant_count = data.variants.len();
                let ver_note = if variant_count > 1 {
                    format!(" • Вариант {} из {}", data.current_variant_idx + 1, variant_count)
                } else {
                    String::new()
                };
                Some(
                    text(format!("{} — {}{}", cur_var.artist, cur_var.title, ver_note))
                        .size(13)
                        .color(iced::Color::from_rgb(0.65, 0.65, 0.7)),
                )
            } else {
                None
            }
        } else if !track_title.is_empty() {
            Some(
                text(format!("{} — {}", track_artist, track_title))
                    .size(13)
                    .color(iced::Color::from_rgb(0.65, 0.65, 0.7)),
            )
        } else {
            None
        };

        let content: Element<'_, Message> = if self.show_lyrics_settings {
            self.view_lyrics_settings()
        } else if self.current_track.is_none() {
            container(
                column![
                    text("🎵").size(40),
                    text(no_track_label).size(16).color(iced::Color::from_rgb(0.7, 0.7, 0.7)),
                ]
                .spacing(12)
                .align_x(Alignment::Center)
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
        } else {
            match &self.lyrics_state {
                LyricsState::None => {
                    Space::new().into()
                }
                LyricsState::Loading { title, artist } => {
                    container(
                        column![
                            text("⏳").size(36),
                            text(loading_label).size(16),
                            text(format!("{} — {}", artist, title))
                                .size(13)
                                .color(iced::Color::from_rgb(0.6, 0.6, 0.6)),
                        ]
                        .spacing(10)
                        .align_x(Alignment::Center)
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .into()
                }
                LyricsState::NotFound { error, .. } => {
                    let ai_btn_content = if self.is_generating_ai_lyrics {
                        "🤖 ИИ распознаёт аудио..."
                    } else {
                        "✨ Распознать текст с помощью ИИ"
                    };

                    let mut not_found_col = column![
                        text("❌").size(36),
                        text(not_found_label).size(16),
                        text(error).size(13).color(iced::Color::from_rgb(0.6, 0.6, 0.6)),
                        Space::new().height(Length::Fixed(12.0)),
                        row![
                            button(text(format!("🔄 {}", retry_label)))
                                .style(button::secondary)
                                .padding([6, 14])
                                .on_press(Message::ReloadLyrics),
                            button(text(ai_btn_content))
                                .style(button::success)
                                .padding([6, 14])
                                .on_press(if self.is_generating_ai_lyrics { Message::Noop } else { Message::GenerateAiLyrics }),
                            button(text("🔍 Настройки / Файл"))
                                .style(button::primary)
                                .padding([6, 14])
                                .on_press(Message::ToggleLyricsSettings),
                        ].spacing(10),
                    ]
                    .spacing(8)
                    .align_x(Alignment::Center);

                    if let Some(ref st) = self.ai_lyrics_status {
                        not_found_col = not_found_col.push(
                            text(st).size(12).color(iced::Color::from_rgb(0.3, 0.85, 0.45))
                        );
                    }

                    container(not_found_col)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .into()
                }
                LyricsState::Found(data) => {
                    let active_idx = if data.is_synced() {
                        data.lines().iter().rposition(|l| l.time_secs <= self.current_pos_secs)
                    } else {
                        None
                    };

                    let line_elements: Vec<Element<'_, Message>> = data
                        .lines()
                        .iter()
                        .enumerate()
                        .map(|(idx, line)| {
                            let is_active = Some(idx) == active_idx;
                            let line_time = line.time_secs;

                            let display_text = if line.text.is_empty() {
                                if is_active { "♪ ♪ ♪" } else { " " }
                            } else {
                                &line.text
                            };

                            let (text_size, text_color) = if is_active {
                                (20, iced::Color::WHITE)
                            } else {
                                (15, iced::Color::from_rgb(0.55, 0.55, 0.58))
                            };

                            let txt = text(display_text)
                                .size(text_size)
                                .color(text_color);

                            let row_content = if is_active {
                                container(
                                    row![
                                        text("▶").size(14).color(iced::Color::from_rgb(0.3, 0.85, 0.45)),
                                        txt,
                                    ]
                                    .spacing(8)
                                    .align_y(Alignment::Center)
                                )
                                .padding([6, 12])
                                .style(container::bordered_box)
                                .width(Length::Fill)
                            } else {
                                container(txt)
                                    .padding([4, 12])
                                    .width(Length::Fill)
                            };

                            if data.is_synced() {
                                mouse_area(row_content)
                                    .on_press(Message::SeekPosition(line_time))
                                    .into()
                            } else {
                                row_content.into()
                            }
                        })
                        .collect();

                    scrollable(
                        column(line_elements)
                            .spacing(6)
                            .padding([10, 5])
                            .width(Length::Fill)
                    )
                    .id(iced::widget::Id::new("lyrics_scroll"))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
                }
            }
        };

        let mut card_content = column![header_row];
        if let Some(sub) = sub_info_opt {
            card_content = card_content.push(sub);
        }
        card_content = card_content
            .push(Space::new().height(Length::Fixed(8.0)))
            .push(content)
            .spacing(6)
            .width(Length::Fill)
            .height(Length::Fill);

        let modal_card = mouse_area(
            container(card_content)
                .width(Length::Fixed(640.0))
                .height(Length::Fixed(560.0))
                .padding(20)
                .style(container::bordered_box)
        )
        .on_press(Message::Noop);

        let backdrop = container(modal_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.72))),
                ..Default::default()
            });

        mouse_area(backdrop)
            .on_press(Message::CloseLyrics)
            .into()
    }

    fn view_lyrics_settings(&self) -> Element<'_, Message> {
        let (title_text, hint_text, search_placeholder, search_btn_text, import_btn_text, variants_heading, empty_variants_text, back_btn_text) = match self.language {
            AppLanguage::Russian => (
                "⚙️ Настройки и выбор варианта текста",
                "Если текущий текст не подходит, выберите другую версию из библиотеки, найдите песню вручную или загрузите свой файл (.lrc / .txt):",
                "Поиск в библиотеке (название, артист)...",
                if self.is_searching_lyrics { "⏳ Поиск..." } else { "🔍 Найти" },
                "📂 Загрузить файл с компьютера (.lrc, .txt)",
                "Доступные варианты текста песни:",
                "Нет доступных вариантов. Попробуйте поиск выше или загрузите файл.",
                "✓ Применить и вернуться к тексту",
            ),
            AppLanguage::English => (
                "⚙️ Lyrics Settings & Version Selection",
                "If the current lyrics don't match, choose another version from the library, search manually, or load your own file (.lrc / .txt):",
                "Search library (title, artist)...",
                if self.is_searching_lyrics { "⏳ Searching..." } else { "🔍 Search" },
                "📂 Load file from computer (.lrc, .txt)",
                "Available lyrics versions:",
                "No versions available. Try searching above or loading a file.",
                "✓ Apply and return to lyrics",
            ),
        };

        let search_row = row![
            text_input(search_placeholder, &self.lyrics_search_query)
                .on_input(Message::LyricsSearchInputChanged)
                .on_submit(Message::SubmitLyricsSearch)
                .padding([6, 10])
                .width(Length::Fill),
            button(text(search_btn_text).size(13))
                .style(button::primary)
                .padding([6, 14])
                .on_press(Message::SubmitLyricsSearch),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let ai_transcribe_btn_text = if self.is_generating_ai_lyrics {
            "⏳ ИИ распознаёт аудио..."
        } else {
            "✨ Распознать через ИИ (Whisper)"
        };

        let import_row = button(
            row![
                text("📂").size(15),
                text(import_btn_text).size(13),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .style(button::secondary)
        .padding([6, 12])
        .on_press(Message::OpenLyricsFileDialog);

        let actions_row = row![
            import_row,
            button(
                row![
                    text("🤖").size(15),
                    text(ai_transcribe_btn_text).size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            )
            .style(button::success)
            .padding([6, 12])
            .on_press(if self.is_generating_ai_lyrics { Message::Noop } else { Message::GenerateAiLyrics }),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let variant_cards: Vec<Element<'_, Message>> = match &self.lyrics_state {
            LyricsState::Found(data) if !data.variants.is_empty() => {
                data.variants
                    .iter()
                    .enumerate()
                    .map(|(idx, var)| {
                        let is_active = idx == data.current_variant_idx;

                        let radio_marker = if is_active { "●" } else { "○" };
                        let radio_color = if is_active {
                            iced::Color::from_rgb(0.3, 0.85, 0.45)
                        } else {
                            iced::Color::from_rgb(0.6, 0.6, 0.6)
                        };

                        let title_line = format!("{} — {}", var.artist, var.title);

                        let sync_badge = if var.is_synced {
                            container(text("⏱ LRC").size(11).color(iced::Color::from_rgb(0.3, 0.85, 0.45)))
                                .padding([2, 6])
                                .style(container::bordered_box)
                        } else {
                            container(text("📄 TXT").size(11).color(iced::Color::from_rgb(0.65, 0.65, 0.65)))
                                .padding([2, 6])
                                .style(container::bordered_box)
                        };

                        let mut extra_info = Vec::new();
                        if let Some(ref alb) = var.album {
                            extra_info.push(format!("Альбом: {}", alb));
                        }
                        if let Some(dur) = var.duration_secs {
                            extra_info.push(format!("{:02}:{:02}", (dur as u32) / 60, (dur as u32) % 60));
                        }
                        extra_info.push(format!("{} строк", var.lines.len()));
                        let extra_str = extra_info.join(" • ");

                        let card_inner = row![
                            text(radio_marker).size(16).color(radio_color),
                            column![
                                row![
                                    text(title_line).size(14).color(if is_active { iced::Color::WHITE } else { iced::Color::from_rgb(0.85, 0.85, 0.85) }),
                                    Space::new().width(Length::Fill),
                                    sync_badge,
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                                text(extra_str).size(11).color(iced::Color::from_rgb(0.55, 0.55, 0.6)),
                            ]
                            .spacing(2)
                            .width(Length::Fill),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center);

                        let card_btn = button(card_inner)
                            .style(if is_active { button::primary } else { button::secondary })
                            .padding([8, 12])
                            .width(Length::Fill)
                            .on_press(Message::SelectLyricsVariant(idx));

                        card_btn.into()
                    })
                    .collect()
            }
            _ => vec![text(empty_variants_text).size(13).color(iced::Color::from_rgb(0.6, 0.6, 0.6)).into()],
        };

        let variants_scroll = scrollable(
            column(variant_cards)
                .spacing(8)
                .padding([4, 2])
                .width(Length::Fill)
        )
        .width(Length::Fill)
        .height(Length::Fill);

        let bottom_row = row![
            Space::new().width(Length::Fill),
            button(text(back_btn_text).size(13))
                .style(button::success)
                .padding([8, 16])
                .on_press(Message::ToggleLyricsSettings),
        ];

        let mut settings_col = column![
            text(title_text).size(16),
            text(hint_text).size(12).color(iced::Color::from_rgb(0.65, 0.65, 0.7)),
            search_row,
            actions_row,
        ];

        if let Some(ref st) = self.ai_lyrics_status {
            settings_col = settings_col.push(
                text(st).size(12).color(iced::Color::from_rgb(0.3, 0.85, 0.45))
            );
        }

        settings_col = settings_col
            .push(Space::new().height(Length::Fixed(4.0)))
            .push(text(variants_heading).size(13))
            .push(variants_scroll)
            .push(bottom_row);

        settings_col
            .spacing(10)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_context_menu(&self, menu: &ContextMenuState) -> Element<'_, Message> {
        let track = &menu.track;
        
        let sc_btn_text = match self.language {
            AppLanguage::Russian => "Открыть на SoundCloud",
            AppLanguage::English => "Open on SoundCloud",
        };
        let add_to_text = match self.language {
            AppLanguage::Russian => "Добавить в...",
            AppLanguage::English => "Add to...",
        };

        let sc_btn = if let Some(ref permalink) = track.permalink_url {
            let url = permalink.clone();
            button(
                row![
                    text("🌐").size(14),
                    text(sc_btn_text).size(14),
                ].spacing(8).align_y(Alignment::Center)
            )
            .width(Length::Fill)
            .style(button::secondary)
            .padding(7)
            .on_press(Message::OpenPermalink(url))
        } else {
            button(text(sc_btn_text).size(14))
                .width(Length::Fill)
                .style(button::secondary)
                .padding(7)
        };

        let add_btn = button(
            row![
                text("➕").size(14),
                text(add_to_text).size(14),
            ].spacing(8).align_y(Alignment::Center)
        )
        .width(Length::Fill)
        .style(button::secondary)
        .padding(7)
        .on_press(Message::ToggleAddSubmenu);

        let mut add_items: Vec<Element<'_, Message>> = Vec::new();
        if menu.show_add_menu {
            let is_in_likes = self.user_likes.iter().any(|t| t.id == track.id);
            let like_label = match (is_in_likes, self.language) {
                (true, AppLanguage::Russian) => "❤️ Уже в Любимых",
                (false, AppLanguage::Russian) => "❤️ В Любимые треки",
                (true, AppLanguage::English) => "❤️ Already in Likes",
                (false, AppLanguage::English) => "❤️ Add to Likes",
            };
            let like_btn = button(text(like_label).size(13))
                .width(Length::Fill)
                .style(button::secondary)
                .padding(6)
                .on_press(Message::ContextMenuLikeTrack(track.clone()));
            add_items.push(like_btn.into());

            if self.user_playlists.is_empty() {
                let no_pl_text = match self.language {
                    AppLanguage::Russian => "   (Нет доступных плейлистов)",
                    AppLanguage::English => "   (No playlists available)",
                };
                add_items.push(text(no_pl_text).size(12).into());
            } else {
                for (p_idx, pl) in self.user_playlists.iter().enumerate() {
                    let pl_title = truncate_str(&pl.title, 18);
                    let pl_btn = button(text(format!("📑 {}", pl_title)).size(13))
                        .width(Length::Fill)
                        .style(button::secondary)
                        .padding(6)
                        .on_press(Message::ContextMenuAddToPlaylist(track.clone(), p_idx));
                    add_items.push(pl_btn.into());
                }
            }
        }

        let delete_opt: Option<Element<'_, Message>> = match menu.source {
            TrackContextSource::Likes { .. } => {
                let del_like_text = match self.language {
                    AppLanguage::Russian => "Удалить из Любимых",
                    AppLanguage::English => "Remove from Likes",
                };
                Some(
                    button(
                        row![
                            text("🗑️").size(14),
                            text(del_like_text).size(14),
                        ].spacing(8).align_y(Alignment::Center)
                    )
                    .width(Length::Fill)
                    .style(button::danger)
                    .padding(7)
                    .on_press(Message::ContextMenuUnlikeTrack(track.clone(), menu.source.clone()))
                    .into()
                )
            }
            TrackContextSource::Playlist { is_owner, track_idx, .. } if is_owner => {
                let del_pl_text = match self.language {
                    AppLanguage::Russian => "Удалить из плейлиста",
                    AppLanguage::English => "Remove from Playlist",
                };
                Some(
                    button(
                        row![
                            text("🗑️").size(14),
                            text(del_pl_text).size(14),
                        ].spacing(8).align_y(Alignment::Center)
                    )
                    .width(Length::Fill)
                    .style(button::danger)
                    .padding(7)
                    .on_press(Message::ContextMenuRemoveFromPlaylist(track_idx))
                    .into()
                )
            }
            _ => None,
        };

        let title_preview = truncate_str(&track.title, 24);
        let artist_preview = truncate_str(&track.artist, 24);

        let header = column![
            text(title_preview).size(13),
            text(artist_preview).size(11),
        ].spacing(2);

        let is_imported = self.audio_cache.is_imported(&track.id.to_string());
        let import_btn_text = match (is_imported, self.language) {
            (false, AppLanguage::Russian) => "Импортировать трек...",
            (false, AppLanguage::English) => "Import track file...",
            (true, AppLanguage::Russian) => "Переимпортировать трек...",
            (true, AppLanguage::English) => "Re-import track file...",
        };
        let import_btn = button(
            row![
                text("📥").size(14),
                text(import_btn_text).size(13),
            ].spacing(8).align_y(Alignment::Center)
        )
        .width(Length::Fill)
        .style(button::secondary)
        .padding(7)
        .on_press(Message::ContextMenuImportTrack(track.clone()));

        let mut menu_col = column![
            header,
            Space::new().height(Length::Fixed(4.0)),
            sc_btn,
            add_btn,
            import_btn,
        ].spacing(4);

        if is_imported {
            let reset_btn_text = match self.language {
                AppLanguage::Russian => "Сбросить импорт (онлайн)",
                AppLanguage::English => "Reset import (use online)",
            };
            let reset_btn = button(
                row![
                    text("🔄").size(14),
                    text(reset_btn_text).size(13),
                ].spacing(8).align_y(Alignment::Center)
            )
            .width(Length::Fill)
            .style(button::secondary)
            .padding(7)
            .on_press(Message::ContextMenuRemoveImport(track.clone()));

            menu_col = menu_col.push(reset_btn);
        }

        for item in add_items {
            menu_col = menu_col.push(item);
        }

        if let Some(del_btn) = delete_opt {
            menu_col = menu_col.push(Space::new().height(Length::Fixed(2.0)));
            menu_col = menu_col.push(del_btn);
        }

        container(menu_col)
            .width(Length::Fixed(260.0))
            .padding(10)
            .style(container::bordered_box)
            .into()
    }

    fn view_track_item<'a>(
        &'a self,
        track: &SoundCloudTrack,
        _idx: usize,
        source: TrackContextSource,
        queue_source: ActiveQueueSource,
        reorder_buttons: Option<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let is_current = self.current_track.as_ref().map_or(false, |cur| cur.id == track.id.to_string());
        let play_icon = if is_current && self.is_playing { "⏸" } else { "▶" };
        
        let is_imported = self.audio_cache.is_imported(&track.id.to_string());
        let effective_duration_ms = if is_imported {
            self.audio_cache.get_imported_duration(&track.id.to_string()).unwrap_or(track.duration)
        } else {
            track.duration
        };
        let duration_secs = effective_duration_ms / 1000;
        let duration_str = format!("{}:{:02}", duration_secs / 60, duration_secs % 60);

        let reorder_widget: Element<'_, Message> = if let Some(btns) = reorder_buttons {
            btns
        } else {
            Space::new().width(Length::Fixed(0.0)).into()
        };

        let is_liked = self.user_likes.iter().any(|t| t.id == track.id);
        let heart_icon = if is_liked { "❤️" } else { "🤍" };
        let heart_btn = button(text(heart_icon).size(14))
            .style(button::secondary)
            .padding(4)
            .on_press(Message::ToggleTrackLike(track.clone()));

        let imported_badge: Element<'_, Message> = if is_imported {
            let badge_text = match self.language {
                AppLanguage::Russian => " [📁 Заменен]",
                AppLanguage::English => " [📁 Imported]",
            };
            text(badge_text).size(11).into()
        } else {
            Space::new().width(Length::Fixed(0.0)).into()
        };

        let restricted_badge: Element<'_, Message> = if track.is_region_restricted() && !is_imported {
            text(" [30s/VPN]").size(10).into()
        } else {
            Space::new().width(Length::Fixed(0.0)).into()
        };

        let track_row = row![
            reorder_widget,
            button(text(play_icon))
                .width(Length::Fixed(36.0))
                .on_press(Message::PlayTrackFrom(track.clone(), queue_source)),
            heart_btn,
            column![
                row![text(track.title.clone()).size(15), imported_badge, restricted_badge].spacing(4).align_y(Alignment::Center),
                text(track.artist.clone()).size(12),
            ]
            .width(Length::Fill),
            text(duration_str).size(13),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let row_container = container(track_row)
            .padding(4)
            .style(if is_current { container::bordered_box } else { container::transparent });

        mouse_area(row_container)
            .on_right_press(Message::OpenTrackContextMenu(track.clone(), source))
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let btn_style = |tab: NavTab| {
            if self.current_tab == tab {
                button::primary
            } else {
                button::secondary
            }
        };

        let logo = column![
            text("🧈 Butter SoundCloud").size(22),
            text("Native Linux Player").size(12),
        ]
        .spacing(4);

        let user_label = if let Some(ref p) = self.profile {
            format!("👤  {}", p.username)
        } else {
            match self.language {
                AppLanguage::Russian => "👤  Мой Профиль".to_string(),
                AppLanguage::English => "👤  My Profile".to_string(),
            }
        };

        let search_label = match self.language {
            AppLanguage::Russian => "🔍  SoundCloud Поиск".to_string(),
            AppLanguage::English => "🔍  SoundCloud Search".to_string(),
        };
        let playlists_label = match self.language {
            AppLanguage::Russian => format!("📑  Мои Плейлисты ({})", self.user_playlists.len()),
            AppLanguage::English => format!("📑  My Playlists ({})", self.user_playlists.len()),
        };
        let likes_label = match self.language {
            AppLanguage::Russian => format!("❤️  Любимые треки ({})", self.user_likes.len()),
            AppLanguage::English => format!("❤️  Liked Tracks ({})", self.user_likes.len()),
        };
        let settings_label = match self.language {
            AppLanguage::Russian => "⚙  Настройки".to_string(),
            AppLanguage::English => "⚙  Settings".to_string(),
        };

        let nav_buttons = column![
            button(text(search_label))
                .width(Length::Fill)
                .style(btn_style(NavTab::Search))
                .on_press(Message::TabSelected(NavTab::Search)),
            button(text(playlists_label))
                .width(Length::Fill)
                .style(btn_style(NavTab::Playlists))
                .on_press(Message::TabSelected(NavTab::Playlists)),
            button(text(likes_label))
                .width(Length::Fill)
                .style(btn_style(NavTab::Likes))
                .on_press(Message::TabSelected(NavTab::Likes)),
            button(text(user_label))
                .width(Length::Fill)
                .style(btn_style(NavTab::Profile))
                .on_press(Message::TabSelected(NavTab::Profile)),
            button(text(settings_label))
                .width(Length::Fill)
                .style(btn_style(NavTab::Settings))
                .on_press(Message::TabSelected(NavTab::Settings)),
        ]
        .spacing(10);

        container(
            column![
                logo,
                Space::new().height(Length::Fixed(20.0)),
                nav_buttons,
                Space::new().height(Length::Fill),
            ]
            .spacing(10)
            .padding(15),
        )
        .width(Length::Fixed(240.0))
        .height(Length::Fill)
        .style(container::bordered_box)
        .into()
    }

    fn view_search(&self) -> Element<'_, Message> {
        let search_title = match self.language {
            AppLanguage::Russian => "Поиск по SoundCloud",
            AppLanguage::English => "SoundCloud Search",
        };
        let search_placeholder = match self.language {
            AppLanguage::Russian => "Название трека, артист или жанр...",
            AppLanguage::English => "Track title, artist or genre...",
        };
        let search_btn_text = match self.language {
            AppLanguage::Russian => "Найти",
            AppLanguage::English => "Search",
        };

        let input = text_input(search_placeholder, &self.search_query)
            .on_input(Message::SearchInputChanged)
            .on_submit(Message::SubmitSearch)
            .padding(10)
            .width(Length::Fill);

        let search_btn = button(text(search_btn_text))
            .padding(10)
            .on_press(Message::SubmitSearch);

        let search_bar = row![input, search_btn].spacing(10).align_y(Alignment::Center);

        let sorted_results = self.apply_sorting(&self.search_results);

        let results_content: Element<'_, Message> = if self.is_searching {
            let searching_text = match self.language {
                AppLanguage::Russian => "Поиск треков на SoundCloud...",
                AppLanguage::English => "Searching SoundCloud tracks...",
            };
            text(searching_text).size(16).into()
        } else if sorted_results.is_empty() {
            let empty_text = match self.language {
                AppLanguage::Russian => "Введите запрос для поиска треков.",
                AppLanguage::English => "Enter query to search tracks.",
            };
            text(empty_text).size(14).into()
        } else {
            let rows: Vec<Element<'_, Message>> = sorted_results
                .iter()
                .enumerate()
                .map(|(idx, t)| {
                    self.view_track_item(
                        t,
                        idx,
                        TrackContextSource::Search,
                        ActiveQueueSource::Search,
                        None,
                    )
                })
                .collect();
            column(rows).spacing(8).into()
        };

        let sort_controls = self.view_sort_controls();

        scrollable(
            column![
                text(search_title).size(26),
                search_bar,
                sort_controls,
                Space::new().height(Length::Fixed(10.0)),
                results_content,
            ]
            .spacing(12)
            .padding(25),
        )
        .id(iced::widget::Id::new("search_scroll"))
        .into()
    }

    fn view_sort_controls(&self) -> Element<'_, Message> {
        let sort_label = match self.language {
            AppLanguage::Russian => "Сортировка очереди:",
            AppLanguage::English => "Queue sorting:",
        };

        let localized_modes: Vec<LocalizedSortMode> = SortMode::ALL
            .iter()
            .map(|&m| LocalizedSortMode { mode: m, lang: self.language })
            .collect();

        let current_localized = LocalizedSortMode { mode: self.sort_mode, lang: self.language };

        let sort_picker = pick_list(
            localized_modes,
            Some(current_localized),
            |lsm| Message::SortModeChanged(lsm.mode),
        )
        .padding(5);

        let dir_btn = button(text(self.sort_direction.label(self.language)))
            .style(button::secondary)
            .padding(5)
            .on_press(Message::ToggleSortDirection);

        row![
            text(sort_label).size(13),
            sort_picker,
            dir_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_playlists(&self) -> Element<'_, Message> {
        if let Some(p_idx) = self.selected_playlist_idx {
            if let Some(pl) = self.user_playlists.get(p_idx) {
                let back_text = match self.language {
                    AppLanguage::Russian => "← Назад к плейлистам",
                    AppLanguage::English => "← Back to Playlists",
                };
                let header = row![
                    button(text(back_text)).on_press(Message::BackToPlaylists),
                    Space::new().width(Length::Fixed(15.0)),
                    column![
                        text(&pl.title).size(22),
                        text(format!("{} • {} треков", pl.author, self.playlist_tracks.len())).size(13),
                    ],
                ]
                .align_y(Alignment::Center);

                let sorted_playlist_tracks = self.apply_sorting(&self.playlist_tracks);

                let track_list: Element<'_, Message> = if self.is_loading_playlist {
                    let loading_text = match self.language {
                        AppLanguage::Russian => "Загрузка треков плейлиста...",
                        AppLanguage::English => "Loading playlist tracks...",
                    };
                    text(loading_text).size(16).into()
                } else if sorted_playlist_tracks.is_empty() {
                    let empty_text = match self.language {
                        AppLanguage::Russian => "В этом плейлисте нет треков.",
                        AppLanguage::English => "This playlist has no tracks.",
                    };
                    text(empty_text).size(14).into()
                } else {
                    let is_default_sort = self.sort_mode == SortMode::Default;
                    let rows: Vec<Element<'_, Message>> = sorted_playlist_tracks.iter().enumerate().map(|(idx, t)| {
                        let reorder_btns = if is_default_sort {
                            Some(
                                row![
                                    button(text("▲")).style(button::secondary).padding(4).on_press(Message::MoveTrack(idx, -1)),
                                    button(text("▼")).style(button::secondary).padding(4).on_press(Message::MoveTrack(idx, 1)),
                                ].spacing(4).into()
                            )
                        } else {
                            None
                        };

                        self.view_track_item(
                            t,
                            idx,
                            TrackContextSource::Playlist { playlist_idx: p_idx, is_owner: true, track_idx: idx },
                            ActiveQueueSource::Playlist,
                            reorder_btns,
                        )
                    }).collect();
                    column(rows).spacing(8).into()
                };

                return scrollable(
                    column![
                        header,
                        Space::new().height(Length::Fixed(10.0)),
                        track_list,
                    ]
                    .spacing(12)
                    .padding(25)
                )
                .id(iced::widget::Id::new("playlist_tracks_scroll"))
                .into();
            }
        }

        let title_text = match self.language {
            AppLanguage::Russian => "Мои Плейлисты SoundCloud",
            AppLanguage::English => "My SoundCloud Playlists",
        };

        let content: Element<'_, Message> = if self.user_playlists.is_empty() {
            let empty_text = match self.language {
                AppLanguage::Russian => "Плейлисты еще не загрузились.",
                AppLanguage::English => "Playlists haven't loaded yet.",
            };
            let load_btn_text = match self.language {
                AppLanguage::Russian => "🔄 Загрузить плейлисты",
                AppLanguage::English => "🔄 Load Playlists",
            };
            column![
                text(empty_text).size(14),
                button(text(load_btn_text))
                    .padding(8)
                    .on_press(Message::SyncAccount),
            ]
            .spacing(8)
            .into()
        } else {
            let open_btn_text = match self.language {
                AppLanguage::Russian => "▶ Открыть плейлист",
                AppLanguage::English => "▶ Open Playlist",
            };
            let list: Vec<Element<'_, Message>> = self
                .user_playlists
                .iter()
                .enumerate()
                .map(|(idx, pl)| {
                    let author_line = match self.language {
                        AppLanguage::Russian => format!("Автор: {} • Треков: {}", pl.author, pl.track_count),
                        AppLanguage::English => format!("Author: {} • Tracks: {}", pl.author, pl.track_count),
                    };
                    container(
                        column![
                            row![
                                text("📑").size(24),
                                column![
                                    text(&pl.title).size(16),
                                    text(author_line).size(12),
                                ]
                                .spacing(2),
                                Space::new().width(Length::Fill),
                                button(text(open_btn_text)).on_press(Message::SelectPlaylist(idx)),
                            ]
                            .align_y(Alignment::Center)
                            .spacing(12),
                        ]
                        .padding(12)
                    )
                    .style(container::bordered_box)
                    .into()
                })
                .collect();

            column(list).spacing(10).into()
        };

        let total_text = match self.language {
            AppLanguage::Russian => format!("Всего плейлистов: {}", self.user_playlists.len()),
            AppLanguage::English => format!("Total playlists: {}", self.user_playlists.len()),
        };
        let refresh_text = match self.language {
            AppLanguage::Russian => "🔄 Обновить",
            AppLanguage::English => "🔄 Refresh",
        };

        scrollable(
            column![
                text(title_text).size(26),
                row![
                    text(total_text).size(15),
                    Space::new().width(Length::Fill),
                    button(text(refresh_text)).on_press(Message::SyncAccount),
                ].align_y(Alignment::Center),
                Space::new().height(Length::Fixed(10.0)),
                content,
            ]
            .spacing(12)
            .padding(25),
        )
        .id(iced::widget::Id::new("playlists_scroll"))
        .into()
    }

    fn view_likes(&self) -> Element<'_, Message> {
        let title_text = match self.language {
            AppLanguage::Russian => "Любимые треки (SoundCloud Likes)",
            AppLanguage::English => "Liked Tracks (SoundCloud Likes)",
        };

        let sorted_likes = self.apply_sorting(&self.user_likes);

        let content: Element<'_, Message> = if sorted_likes.is_empty() {
            let empty_text = match self.language {
                AppLanguage::Russian => "Список любимых треков пуст или загружается...",
                AppLanguage::English => "Liked tracks list is empty or loading...",
            };
            let refresh_btn_text = match self.language {
                AppLanguage::Russian => "🔄 Обновить из SoundCloud",
                AppLanguage::English => "🔄 Refresh from SoundCloud",
            };
            column![
                text(empty_text).size(14),
                button(text(refresh_btn_text))
                    .padding(8)
                    .on_press(Message::SyncAccount),
            ]
            .spacing(8)
            .into()
        } else {
            let rows: Vec<Element<'_, Message>> = sorted_likes
                .iter()
                .enumerate()
                .map(|(idx, t)| {
                    self.view_track_item(
                        t,
                        idx,
                        TrackContextSource::Likes { track_idx: idx },
                        ActiveQueueSource::Likes,
                        None,
                    )
                })
                .collect();
            column(rows).spacing(8).into()
        };

        let total_text = match self.language {
            AppLanguage::Russian => format!("Всего треков в Любимых: {}", self.user_likes.len()),
            AppLanguage::English => format!("Total liked tracks: {}", self.user_likes.len()),
        };
        let refresh_text = match self.language {
            AppLanguage::Russian => "🔄 Синхронизировать с SoundCloud",
            AppLanguage::English => "🔄 Sync with SoundCloud",
        };

        let sort_controls = self.view_sort_controls();

        scrollable(
            column![
                text(title_text).size(26),
                row![
                    text(total_text).size(15),
                    Space::new().width(Length::Fill),
                    button(text(refresh_text)).on_press(Message::SyncAccount),
                ].align_y(Alignment::Center),
                sort_controls,
                Space::new().height(Length::Fixed(10.0)),
                content,
            ]
            .spacing(12)
            .padding(25),
        )
        .id(iced::widget::Id::new("likes_scroll"))
        .into()
    }

    fn view_profile(&self) -> Element<'_, Message> {
        let title_text = match self.language {
            AppLanguage::Russian => "Мой Профиль SoundCloud",
            AppLanguage::English => "My SoundCloud Profile",
        };

        let sync_btn_text = match self.language {
            AppLanguage::Russian => "🔄 Синхронизировать профиль",
            AppLanguage::English => "🔄 Sync Profile",
        };

        let profile_content: Element<'_, Message> = if let Some(ref p) = self.profile {
            let full_name_display = p.full_name.clone().unwrap_or_else(|| p.username.clone());
            let stats_likes = match self.language {
                AppLanguage::Russian => format!("❤️ Любимых треков: {}", p.likes_count),
                AppLanguage::English => format!("❤️ Liked Tracks: {}", p.likes_count),
            };
            let stats_playlists = match self.language {
                AppLanguage::Russian => format!("📑 Избранных плейлистов: {}", p.playlist_likes_count),
                AppLanguage::English => format!("📑 Liked Playlists: {}", p.playlist_likes_count),
            };
            let user_id_display = format!("🆔 SoundCloud ID: {}", p.id);

            container(
                column![
                    row![
                        text("👤").size(48),
                        column![
                            text(full_name_display).size(22),
                            text(format!("@{}", p.username)).size(15),
                            text(user_id_display).size(13),
                        ]
                        .spacing(4),
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center),
                    Space::new().height(Length::Fixed(12.0)),
                    text(stats_likes).size(16),
                    text(stats_playlists).size(16),
                ]
                .spacing(8)
                .padding(20)
            )
            .style(container::bordered_box)
            .into()
        } else {
            let loading_text = match self.language {
                AppLanguage::Russian => "Загрузка профиля SoundCloud...",
                AppLanguage::English => "Loading SoundCloud Profile...",
            };
            text(loading_text).size(16).into()
        };

        scrollable(
            column![
                text(title_text).size(26),
                profile_content,
                Space::new().height(Length::Fixed(10.0)),
                button(text(sync_btn_text))
                    .padding(10)
                    .on_press(Message::SyncAccount),
            ]
            .spacing(15)
            .padding(25),
        )
        .into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let title_text = match self.language {
            AppLanguage::Russian => "Настройки Butter SoundCloud",
            AppLanguage::English => "Butter SoundCloud Settings",
        };
        let lang_title = match self.language {
            AppLanguage::Russian => "Язык интерфейса",
            AppLanguage::English => "Interface Language",
        };

        let lang_picker = pick_list(
            &AppLanguage::ALL[..],
            Some(self.language),
            Message::LanguageChanged,
        )
        .padding(8);

        let lang_section = column![
            text(lang_title).size(16),
            lang_picker,
        ]
        .spacing(6);

        let browser_section_title = match self.language {
            AppLanguage::Russian => "Авторизация через браузер Linux",
            AppLanguage::English => "Linux Browser Session Auth",
        };
        let browser_sync_btn = match self.language {
            AppLanguage::Russian => "🔄 Синхронизировать с браузером",
            AppLanguage::English => "🔄 Sync with Browser",
        };

        let browser_label = if self.browser_session.oauth_token.is_some() {
            format!("Браузер: {} (OAuth найден)", self.browser_session.browser_name)
        } else {
            "Браузерная сессия: Не найдена".to_string()
        };

        let dd_text = if self.browser_session.has_datadome {
            "DataDome Cookie: Активна (Обход блокировок включен)"
        } else {
            "DataDome Cookie: Не обнаружена"
        };

        let browser_section = container(
            column![
                row![
                    text(browser_section_title).size(16),
                    Space::new().width(Length::Fill),
                    button(text(browser_sync_btn))
                        .style(button::secondary)
                        .padding(6)
                        .on_press(Message::SyncBrowserAuth),
                ]
                .align_y(Alignment::Center),
                text(browser_label).size(13),
                text(dd_text).size(13),
            ]
            .spacing(8)
        )
        .style(container::bordered_box)
        .padding(12);

        let user_id_placeholder = match self.language {
            AppLanguage::Russian => "Введите ваш SoundCloud User ID...",
            AppLanguage::English => "Enter your SoundCloud User ID...",
        };
        let user_section = column![
            text("SoundCloud User ID").size(16),
            text_input(user_id_placeholder, &self.user_id)
                .on_input(Message::UserIdChanged)
                .padding(8),
        ]
        .spacing(6);

        let oauth_title = match self.language {
            AppLanguage::Russian => "OAuth Token сессии SoundCloud",
            AppLanguage::English => "SoundCloud Session OAuth Token",
        };
        let oauth_placeholder = match self.language {
            AppLanguage::Russian => "Вставьте OAuth токен...",
            AppLanguage::English => "Paste OAuth token...",
        };
        let oauth_section = column![
            text(oauth_title).size(16),
            text_input(oauth_placeholder, &self.oauth_token)
                .on_input(Message::OAuthTokenChanged)
                .padding(8),
        ]
        .spacing(6);

        let proxy_title = match self.language {
            AppLanguage::Russian => "Использовать SOCKS5 / HTTP Прокси (обход ограничений региона)",
            AppLanguage::English => "Use SOCKS5 / HTTP Proxy (bypass region restrictions)",
        };
        let proxy_hint = match self.language {
            AppLanguage::Russian => "Треки с региональным ограничением (30 сек) будут скачиваться полностью через прокси.",
            AppLanguage::English => "Region-restricted tracks (30 sec) will be downloaded in full via proxy.",
        };
        let proxy_section = column![
            row![
                text(proxy_title).size(15),
                Space::new().width(Length::Fill),
                checkbox(self.proxy_enabled)
                    .on_toggle(Message::ProxyToggled),
            ]
            .align_y(Alignment::Center),
            text(proxy_hint).size(12),
            text_input("socks5h://127.0.0.1:12334", &self.proxy_url)
                .on_input(Message::ProxyUrlChanged)
                .padding(8),
        ]
        .spacing(6);

        let cache_size = self.audio_cache.get_cache_size_mb();
        let cache_label = match self.language {
            AppLanguage::Russian => format!("💾 Размер кэша треков: {:.1} МБ", cache_size),
            AppLanguage::English => format!("💾 Audio Cache Size: {:.1} MB", cache_size),
        };
        let clear_cache_text = match self.language {
            AppLanguage::Russian => "🗑 Очистить кэш",
            AppLanguage::English => "🗑 Clear Cache",
        };
        let cache_section = container(
            row![
                text(cache_label).size(14),
                Space::new().width(Length::Fill),
                button(text(clear_cache_text))
                    .style(button::secondary)
                    .padding(6)
                    .on_press(Message::ClearCache),
            ]
            .align_y(Alignment::Center)
        )
        .style(container::bordered_box)
        .padding(12);

        let save_btn_text = match self.language {
            AppLanguage::Russian => "💾 Сохранить и применить",
            AppLanguage::English => "💾 Save & Apply",
        };
        let save_btn = button(text(save_btn_text))
            .padding(10)
            .on_press(Message::SaveSettings);

        let saved_notification = if let Some(ref msg) = self.settings_saved_msg {
            text(msg).size(14)
        } else {
            text("")
        };

        scrollable(
            column![
                text(title_text).size(26),
                lang_section,
                Space::new().height(Length::Fixed(5.0)),
                browser_section,
                Space::new().height(Length::Fixed(5.0)),
                user_section,
                Space::new().height(Length::Fixed(5.0)),
                oauth_section,
                Space::new().height(Length::Fixed(5.0)),
                proxy_section,
                Space::new().height(Length::Fixed(5.0)),
                cache_section,
                Space::new().height(Length::Fixed(10.0)),
                row![save_btn, saved_notification].spacing(15).align_y(Alignment::Center),
            ]
            .spacing(15)
            .padding(25),
        )
        .into()
    }

    fn view_player_bar(&self) -> Element<'_, Message> {
        let (no_track_title, no_track_sub) = match self.language {
            AppLanguage::Russian => ("Трек не выбран", "Выберите трек из плейлиста или поиска"),
            AppLanguage::English => ("No track selected", "Select a track from playlist or search"),
        };
        let (track_title, track_artist, duration_secs) = if let Some(ref t) = self.current_track {
            (t.title.clone(), t.artist.clone(), t.duration_secs)
        } else {
            (no_track_title.into(), no_track_sub.into(), 0.0)
        };

        let is_current_liked = self.current_track.as_ref().map_or(false, |cur| {
            self.user_likes.iter().any(|t| t.id.to_string() == cur.id)
        });
        let cur_heart_icon = if is_current_liked { "❤️" } else { "🤍" };
        let cur_heart_btn = button(text(cur_heart_icon).size(16))
            .style(button::secondary)
            .padding(4)
            .on_press(Message::CurrentTrackLikeToggled);

        let track_info = row![
            text("🎵").size(28),
            cur_heart_btn,
            column![
                text(track_title).size(15),
                text(track_artist).size(12),
            ]
            .spacing(2),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fixed(290.0));

        let play_btn_icon = if self.is_loading {
            "⏳"
        } else if self.is_playing {
            "⏸"
        } else {
            "▶"
        };

        let repeat_btn_style = match self.repeat_mode {
            RepeatMode::Off => button::secondary,
            RepeatMode::All | RepeatMode::One => button::primary,
        };
        let shuffle_btn_style = if self.shuffle_mode { button::primary } else { button::secondary };

        let current_m = (self.current_pos_secs as u64) / 60;
        let current_s = (self.current_pos_secs as u64) % 60;
        let total_m = (duration_secs as u64) / 60;
        let total_s = (duration_secs as u64) % 60;

        let max_slider = if duration_secs > 0.0 { duration_secs } else { 1.0_f32 };
        let clamped_pos = self.current_pos_secs.clamp(0.0, max_slider);

        let seek_bar = row![
            text(format!("{:02}:{:02}", current_m, current_s)).size(12),
            slider(0.0..=max_slider, clamped_pos, Message::SeekPosition)
                .step(1.0_f32)
                .width(Length::Fill),
            text(format!("{:02}:{:02}", total_m, total_s)).size(12),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        let lyrics_btn_style = if self.show_lyrics { button::primary } else { button::secondary };
        let lyrics_btn = button(text("🎤").size(15))
            .style(lyrics_btn_style)
            .padding([4, 8])
            .on_press(Message::ToggleLyrics);

        let buttons_row = row![
            lyrics_btn,
            button(text("🔀")).style(shuffle_btn_style).on_press(Message::ToggleShuffle),
            button(text("⏮")).on_press(Message::PreviousTrack),
            button(text(play_btn_icon)).padding(8).on_press(Message::TogglePlayPause),
            button(text("⏭")).on_press(Message::NextTrack),
            button(text(self.repeat_mode.label(self.language))).style(repeat_btn_style).on_press(Message::CycleRepeatMode),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let center_controls = column![
            seek_bar,
            buttons_row,
            text(&self.playback_status).size(11),
        ]
        .spacing(4)
        .align_x(Alignment::Center)
        .width(Length::Fill);

        let vol_pct = (self.volume * 100.0).round() as u32;
        let volume_control = row![
            text(if self.volume > 0.5 { "🔊" } else if self.volume > 0.0 { "🔉" } else { "🔇" }).size(18),
            slider(0.0..=1.0, self.volume, Message::VolumeChanged)
                .step(0.01_f32)
                .width(Length::Fixed(90.0)),
            text(format!("{}%", vol_pct)).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fixed(160.0));

        container(
            row![
                track_info,
                center_controls,
                volume_control,
            ]
            .padding(10)
            .align_y(Alignment::Center),
        )
        .style(container::bordered_box)
        .into()
    }
}

async fn download_hls_via_ffmpeg(
    m3u8_url: &str,
    proxy_url: Option<String>,
) -> Result<Bytes, String> {
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.arg("-y")
       .arg("-v").arg("error")
       .arg("-headers").arg(format!("User-Agent: {}\r\n", paths::default_user_agent()));
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: не показывать консоль ffmpeg

    if let Some(ref p) = proxy_url {
        let p = p.trim();
        if !p.is_empty() {
            cmd.arg("-http_proxy").arg(p);
        }
    }

    cmd.arg("-i").arg(m3u8_url)
       .arg("-f").arg("mp3")
       .arg("-b:a").arg("192k")
       .arg("pipe:1");

    let output = match cmd.output().await {
        Ok(out) => out,
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                return Err("ffmpeg не найден в системе. Установите ffmpeg для воспроизведения потоков: sudo apt install ffmpeg (или pacman -S ffmpeg)".to_string());
            } else {
                return Err(format!("Ошибка запуска ffmpeg: {}", e));
            }
        }
    };

    if !output.status.success() {
        let err_text = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ffmpeg ошибка конвертации ({}): {}", output.status, err_text.trim()));
    }

    if output.stdout.is_empty() {
        return Err("ffmpeg завершился с пустым выводом аудио".to_string());
    }

    Ok(Bytes::from(output.stdout))
}

async fn download_audio_bytes(
    url: String,
    info: PlayingTrackInfo,
    proxy_url: Option<String>,
) -> Result<(PlayingTrackInfo, Bytes), String> {
    println!("[STREAM START] Скачивание аудиопотока: {}", url);

    if url.contains(".m3u8") || url.contains("/hls") {
        println!("[STREAM HLS] Загрузка HLS потока через ffmpeg...");
        let start = Instant::now();
        let bytes = download_hls_via_ffmpeg(&url, proxy_url).await?;
        println!("[STREAM HLS DONE] Загружено {} байт за {:?}", bytes.len(), start.elapsed());
        return Ok((info, bytes));
    }

    let mut builder = reqwest::Client::builder();
    
    if let Some(ref proxy_str) = proxy_url {
        let proxy_str = proxy_str.trim();
        if !proxy_str.is_empty() {
            if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
                builder = builder.proxy(proxy);
            }
        }
    }
    
    let client = builder.build().map_err(|e| format!("Client build error: {}", e))?;
    let start = Instant::now();
    let resp = client.get(&url).header("User-Agent", paths::default_user_agent()).send().await.map_err(|e| format!("Stream network error: {}", e))?;
    
    println!("[STREAM RESPONSE] HTTP Status: {} (за {:?})", resp.status(), start.elapsed());
    
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let bytes = resp.bytes().await.map_err(|e| format!("Stream bytes error: {}", e))?;

    if bytes.starts_with(b"#EXTM3U") {
        println!("[STREAM HLS] Обнаружен плейлист #EXTM3U в ответе, конвертация через ffmpeg...");
        let bytes = download_hls_via_ffmpeg(&url, proxy_url).await?;
        println!("[STREAM HLS DONE] Загружено {} байт", bytes.len());
        return Ok((info, bytes));
    }

    println!("[STREAM DONE] Загружено {} байт", bytes.len());
    Ok((info, bytes))
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count > max_chars {
        let prefix: String = s.chars().take(max_chars).collect();
        format!("{}...", prefix)
    } else {
        s.to_string()
    }
}

async fn pick_and_import_track(
    track: SoundCloudTrack,
) -> Result<(SoundCloudTrack, Bytes, Option<u64>, String), String> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title("Выберите аудиофайл для замены трека")
        .add_filter("Аудиофайлы", &["mp3", "wav", "flac", "ogg", "oga", "m4a", "aac", "opus"]);

    let handle = dialog
        .pick_file()
        .await
        .ok_or_else(|| "Выбор файла отменен".to_string())?;

    let path = handle.path().to_path_buf();
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "imported_track.mp3".to_string());

    let data = tokio::fs::read(&path)
        .await
        .map_err(|e| format!("Не удалось прочитать файл: {}", e))?;

    if data.is_empty() {
        return Err("Выбранный файл пуст (0 байт)".to_string());
    }
    let bytes = Bytes::from(data);

    let cursor = std::io::Cursor::new(bytes.clone());
    let duration_ms = match rodio::Decoder::new(cursor) {
        Ok(decoder) => {
            use rodio::Source;
            if let Some(d) = decoder.total_duration() {
                Some(d.as_millis() as u64)
            } else {
                let channels = decoder.channels();
                let sample_rate = decoder.sample_rate();
                if channels > 0 && sample_rate > 0 {
                    let sample_count = decoder.convert_samples::<f32>().count();
                    let secs = (sample_count as f64) / (channels as f64 * sample_rate as f64);
                    Some((secs * 1000.0) as u64)
                } else {
                    None
                }
            }
        }
        Err(e) => {
            return Err(format!(
                "Неподдерживаемый аудиоформат ({}). Поддерживаются MP3, WAV, FLAC, OGG.",
                e
            ));
        }
    };

    Ok((track, bytes, duration_ms, filename))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_hls_download_and_decode() {
        let client = SoundCloudClient::new();
        let likes = client.fetch_user_likes("1343604030", None).await.unwrap();
        let track = &likes[0];
        let stream_url = client.get_stream_url(track, None).await.unwrap();
        println!("Testing HLS stream download: {}", stream_url);
        
        let info = PlayingTrackInfo {
            id: track.id.to_string(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            duration_secs: (track.duration as f32) / 1000.0,
            raw_track: track.clone(),
        };

        let (final_info, bytes) = download_audio_bytes(stream_url, info, None).await.unwrap();
        assert!(!bytes.is_empty());
        println!("Downloaded audio bytes: {} for '{}'", bytes.len(), final_info.title);

        let cursor = std::io::Cursor::new(bytes);
        let decoder = rodio::Decoder::new(cursor).unwrap();
        use rodio::Source;
        assert!(decoder.channels() > 0);
        assert!(decoder.sample_rate() > 0);
        println!("Successfully decoded: channels={}, rate={}", decoder.channels(), decoder.sample_rate());
    }
}
