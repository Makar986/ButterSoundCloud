mod audio;
mod soundcloud;
mod audio_cache;

use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, row, scrollable, slider, stack, text, text_input, Space,
};
use iced::{Alignment, Element, Length, Point, Subscription, Task, Theme};
use audio::player::AudioPlayer;
use soundcloud::{SoundCloudClient, SoundCloudTrack, SoundCloudPlaylist, SoundCloudUserProfile, BrowserAuthSession};
use audio_cache::AudioCache;
use std::sync::Arc;
use bytes::Bytes;
use std::time::{Duration, Instant};

pub fn main() -> iced::Result {
    env_logger::init();
    println!("============================================================");
    println!("🧈 [Butter SoundCloud] Native Linux Player");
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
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
        
        let browser_session = SoundCloudClient::extract_browser_session();
        let default_user_id = "1343604030".to_string();
        let default_oauth = browser_session.oauth_token.clone().unwrap_or_else(|| "2-329470-1343604030-TBfJQkUM7AogH".to_string());

        player.set_volume(0.85);

        Self {
            player,
            soundcloud,
            audio_cache,
            current_tab: NavTab::Playlists,
            language: AppLanguage::Russian,
            user_id: default_user_id,
            oauth_token: default_oauth,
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
            volume: 0.85,
            playback_status: "Ожидание выбора трека".to_string(),
            repeat_mode: RepeatMode::All,
            shuffle_mode: false,
            current_pos_secs: 0.0,
            proxy_enabled: false,
            proxy_url: "socks5h://127.0.0.1:12334".to_string(),
            settings_saved_msg: None,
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

        println!("[BOOT] Автозагрузка плейлистов и профиля SoundCloud (ID: {})...", user_id);

        let t_profile = {
            let c = client.clone();
            let u = user_id.clone();
            let p = proxy.clone();
            Task::perform(async move { c.fetch_user_profile(&u, p).await }, Message::ProfileLoaded)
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

                println!("[SYNC] Синхронизация аккаунта SoundCloud (ID: {})...", user_id);

                let t_profile = {
                    let c = client.clone();
                    let u = user_id.clone();
                    let p = proxy.clone();
                    Task::perform(async move { c.fetch_user_profile(&u, p).await }, Message::ProfileLoaded)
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
                println!("[SYNC SUCCESS] Профиль: {} (Likes: {}, Playlists: {})", profile.username, profile.likes_count, profile.playlist_likes_count);
                self.profile = Some(profile);
            }
            Message::ProfileLoaded(Err(e)) => {
                self.is_syncing = false;
                eprintln!("[SYNC ERROR] Ошибка профиля: {}", e);
            }
            Message::PlaylistsLoaded(Ok(playlists)) => {
                self.is_syncing = false;
                println!("[SYNC SUCCESS] Загружено {} плейлистов с SoundCloud", playlists.len());
                self.user_playlists = playlists;
            }
            Message::PlaylistsLoaded(Err(e)) => {
                self.is_syncing = false;
                eprintln!("[SYNC ERROR] Ошибка плейлистов: {}", e);
            }
            Message::LikesLoaded(Ok(likes)) => {
                self.is_syncing = false;
                println!("[SYNC SUCCESS] Загружено {} лайков с SoundCloud", likes.len());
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
            Message::PlaylistTracksLoaded(Ok(tracks)) => {
                self.is_loading_playlist = false;
                println!("[PLAYLIST READY] Загружено {} треков плейлиста", tracks.len());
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
                let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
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
            Message::TrackLikeToggled(Ok((track_id, is_liked))) => {
                if is_liked {
                    println!("[SOUNDCLOUD] ✔ Трек #{} успешно синхронизирован с SoundCloud", track_id);
                    self.playback_status = format!("✔ Трек добавлен в Любимые и синхронизирован с SoundCloud!");
                } else {
                    println!("[SOUNDCLOUD] ✔ Трек #{} удален из SoundCloud", track_id);
                    self.playback_status = format!("✔ Трек удален из Любимых на SoundCloud");
                }
            }
            Message::TrackLikeToggled(Err(e)) => {
                eprintln!("[SOUNDCLOUD ERROR] Ошибка синхронизации с SoundCloud: {}", e);
                self.playback_status = "✔ Трек сохранен в Любимые локально в плеере".to_string();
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
            Message::SearchResultsReceived(Ok(results)) => {
                self.is_searching = false;
                println!("[SEARCH SUCCESS] Получено {} треков с SoundCloud", results.len());
                self.search_results = results;
            }
            Message::SearchResultsReceived(Err(e)) => {
                self.is_searching = false;
                eprintln!("[SEARCH ERROR] {}", e);
                self.playback_status = format!("Ошибка поиска: {}", e);
            }
            Message::PlayTrackFrom(track, source) => {
                self.active_queue_source = Some(source);
                let duration_secs = (track.duration as f32) / 1000.0;
                
                let track_info = PlayingTrackInfo {
                    id: track.id.to_string(),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    duration_secs,
                    raw_track: track.clone(),
                };

                self.current_track = Some(track_info.clone());
                self.current_pos_secs = 0.0;
                self.is_loading = true;
                self.playback_status = format!("Загрузка: {} - {}...", track_info.artist, track_info.title);

                let client = self.soundcloud.clone();
                let cache = self.audio_cache.clone();
                let proxy = if self.proxy_enabled { Some(self.proxy_url.clone()) } else { None };

                println!("[TRACK PLAY] Воспроизведение трека: '{}' (ID: {})", track_info.title, track_info.id);

                return Task::perform(
                    async move {
                        if let Some(cached_bytes) = cache.get_cached(&track_info.id) {
                            println!("[CACHE HIT] ✔ Трек '{}' загружен из кэша (0 мс, {} байт)", track_info.title, cached_bytes.len());
                            return Ok((track_info, cached_bytes));
                        }

                        let stream_url = client.get_stream_url(&track, proxy.clone()).await?;
                        let (info, bytes) = download_audio_bytes(stream_url, track_info, proxy).await?;
                        cache.save_to_cache(&info.id, &bytes);
                        println!("[CACHE SAVE] ✔ Трек '{}' сохранен в кэш", info.title);
                        Ok((info, bytes))
                    },
                    Message::TrackDownloaded,
                );
            }
            Message::TrackDownloaded(Ok((info, bytes))) => {
                println!("[AUDIO SUCCESS] Получено {} байт для '{}'", bytes.len(), info.title);
                self.is_loading = false;
                if let Err(e) = self.player.play_bytes(bytes) {
                    eprintln!("[AUDIO ENGINE ERROR] {}", e);
                    self.playback_status = format!("Ошибка воспроизведения: {}", e);
                    self.is_playing = false;
                } else {
                    println!("[AUDIO ENGINE] Воспроизведение запущено: {} - {}", info.artist, info.title);
                    self.is_playing = true;
                    self.player.set_volume(self.volume);
                    self.current_pos_secs = 0.0;
                    self.playback_status = format!("Играет: {} - {}", info.artist, info.title);
                }
            }
            Message::TrackDownloaded(Err(e)) => {
                eprintln!("[STREAM ERROR] {}", e);
                self.is_loading = false;
                self.is_playing = false;
                self.playback_status = format!("Ошибка загрузки аудио: {}", e);
            }
            Message::TogglePlayPause => {
                if self.is_playing {
                    self.player.pause();
                    self.is_playing = false;
                    self.playback_status = "Пауза".to_string();
                } else {
                    self.player.resume();
                    self.is_playing = true;
                    if let Some(ref t) = self.current_track {
                        self.playback_status = format!("Играет: {} - {}", t.artist, t.title);
                    }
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
                println!("[AUDIO ENGINE] Громкость: {:.0}%", val * 100.0);
            }
            Message::CycleRepeatMode => {
                self.repeat_mode = self.repeat_mode.next();
                println!("[AUDIO MODE] Режим повтора: {:?}", self.repeat_mode);
            }
            Message::ToggleShuffle => {
                self.shuffle_mode = !self.shuffle_mode;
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
                }
            }
            Message::LanguageChanged(lang) => {
                self.language = lang;
            }
            Message::UserIdChanged(id) => {
                self.user_id = id;
            }
            Message::OAuthTokenChanged(tok) => {
                self.oauth_token = tok;
            }
            Message::ProxyToggled(enabled) => {
                self.proxy_enabled = enabled;
            }
            Message::ProxyUrlChanged(url) => {
                self.proxy_url = url;
            }
            Message::SaveSettings => {
                self.settings_saved_msg = Some("✔ Настройки сохранены!".to_string());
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
        let player_bar = self.view_player_bar();

        let app_layout = column![
            row![sidebar, main_content].height(Length::Fill),
            player_bar,
        ];

        if let Some(ref menu) = self.context_menu {
            let backdrop = mouse_area(
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
            )
            .on_press(Message::CloseContextMenu)
            .on_right_press(Message::CloseContextMenu);

            let menu_widget = self.view_context_menu(menu);

            let menu_x = (menu.position.x - 10.0).max(10.0).min(900.0);
            let menu_y = (menu.position.y - 10.0).max(10.0).min(520.0);

            let positioned_menu = container(
                column![
                    Space::new().height(Length::Fixed(menu_y)),
                    row![
                        Space::new().width(Length::Fixed(menu_x)),
                        menu_widget,
                    ]
                ]
            )
            .width(Length::Fill)
            .height(Length::Fill);

            stack![app_layout, backdrop, positioned_menu].into()
        } else {
            app_layout.into()
        }
    }

    fn view_context_menu(&self, menu: &ContextMenuState) -> Element<'_, Message> {
        let track = &menu.track;
        let permalink = track.permalink_url.clone();

        let no_link_text = match self.language {
            AppLanguage::Russian => "SoundCloud (нет ссылки)",
            AppLanguage::English => "SoundCloud (no link)",
        };

        let sc_btn: Element<'_, Message> = if let Some(url) = permalink {
            button(
                row![
                    text("🔗").size(14),
                    text("SoundCloud").size(14),
                ].spacing(8).align_y(Alignment::Center)
            )
            .width(Length::Fill)
            .style(button::secondary)
            .padding(7)
            .on_press(Message::OpenPermalink(url))
            .into()
        } else {
            button(
                row![
                    text("🔗").size(14),
                    text(no_link_text).size(14),
                ].spacing(8).align_y(Alignment::Center)
            )
            .width(Length::Fill)
            .style(button::secondary)
            .padding(7)
            .into()
        };

        let add_to_text = match (menu.show_add_menu, self.language) {
            (true, AppLanguage::Russian) => "Добавить в ▾",
            (false, AppLanguage::Russian) => "Добавить в ▸",
            (true, AppLanguage::English) => "Add to ▾",
            (false, AppLanguage::English) => "Add to ▸",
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

        let mut menu_col = column![
            header,
            Space::new().height(Length::Fixed(4.0)),
            sc_btn,
            add_btn,
        ].spacing(4);

        for item in add_items {
            menu_col = menu_col.push(item);
        }

        if let Some(del_btn) = delete_opt {
            menu_col = menu_col.push(Space::new().height(Length::Fixed(2.0)));
            menu_col = menu_col.push(del_btn);
        }

        container(menu_col)
            .width(Length::Fixed(240.0))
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
        let duration_secs = track.duration / 1000;
        let duration_str = format!("{}:{:02}", duration_secs / 60, duration_secs % 60);

        let reorder_widget: Element<'_, Message> = if let Some(btns) = reorder_buttons {
            btns
        } else {
            Space::new().width(Length::Fixed(0.0)).into()
        };

        let track_row = row![
            reorder_widget,
            button(text(play_icon))
                .width(Length::Fixed(36.0))
                .on_press(Message::PlayTrackFrom(track.clone(), queue_source)),
            column![
                text(track.title.clone()).size(15),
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
        .spacing(8);

        let user_info = if let Some(ref p) = self.profile {
            column![
                text(format!("SoundCloud: {}", p.username)).size(13),
                text(format!("ID: {}", p.id)).size(11),
                text(format!("Likes: {}", p.likes_count)).size(11),
            ]
            .spacing(4)
        } else {
            let sync_text = match self.language {
                AppLanguage::Russian => "Синхронизация...",
                AppLanguage::English => "Syncing...",
            };
            column![
                text(sync_text).size(13),
            ]
        };

        let status_prefix = match self.language {
            AppLanguage::Russian => "Статус",
            AppLanguage::English => "Status",
        };
        let footer = column![
            user_info,
            Space::new().height(Length::Fixed(10.0)),
            text(format!("{}: {}", status_prefix, self.playback_status)).size(11),
        ]
        .spacing(4);

        container(
            column![
                logo,
                Space::new().height(Length::Fixed(15.0)),
                nav_buttons,
                Space::new().height(Length::Fill),
                footer,
            ]
            .spacing(10)
            .padding(15)
        )
        .width(Length::Fixed(240.0))
        .height(Length::Fill)
        .style(container::bordered_box)
        .into()
    }

    fn view_sort_bar(&self) -> Element<'_, Message> {
        let sort_label = match self.language {
            AppLanguage::Russian => "Сортировка:",
            AppLanguage::English => "Sort:",
        };
        let sort_options: Vec<LocalizedSortMode> = SortMode::ALL
            .iter()
            .map(|&m| LocalizedSortMode { mode: m, lang: self.language })
            .collect();
        let selected_option = LocalizedSortMode { mode: self.sort_mode, lang: self.language };

        row![
            text(sort_label).size(13),
            pick_list(
                sort_options,
                Some(selected_option),
                |opt| Message::SortModeChanged(opt.mode),
            )
            .text_size(13)
            .padding(5),
            button(text(self.sort_direction.label(self.language)))
                .style(button::secondary)
                .padding(6)
                .on_press(Message::ToggleSortDirection),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_search(&self) -> Element<'_, Message> {
        let title_text = match self.language {
            AppLanguage::Russian => "Поиск на SoundCloud",
            AppLanguage::English => "SoundCloud Search",
        };
        let placeholder_text = match self.language {
            AppLanguage::Russian => "Введите трек, артиста или альбом...",
            AppLanguage::English => "Enter track, artist or album...",
        };
        let search_btn_text = if self.is_searching {
            match self.language {
                AppLanguage::Russian => "⏳ Ищу...",
                AppLanguage::English => "⏳ Searching...",
            }
        } else {
            match self.language {
                AppLanguage::Russian => "🔍 Найти",
                AppLanguage::English => "🔍 Search",
            }
        };

        let search_row = row![
            text_input(placeholder_text, &self.search_query)
                .on_input(Message::SearchInputChanged)
                .on_submit(Message::SubmitSearch)
                .padding(10),
            button(text(search_btn_text))
                .padding(10)
                .on_press(Message::SubmitSearch),
        ]
        .spacing(10);

        let sorted_results = self.apply_sorting(&self.search_results);

        let results_view: Element<'_, Message> = if sorted_results.is_empty() {
            let empty_text = match self.language {
                AppLanguage::Russian => "Нет результатов. Введите запрос и нажмите «Найти».",
                AppLanguage::English => "No results. Enter a query and click 'Search'.",
            };
            container(text(empty_text).size(14))
                .padding(20)
                .into()
        } else {
            let items: Vec<Element<'_, Message>> = sorted_results
                .iter()
                .enumerate()
                .map(|(idx, track)| {
                    self.view_track_item(
                        track,
                        idx,
                        TrackContextSource::Search,
                        ActiveQueueSource::Search,
                        None,
                    )
                })
                .collect();

            column(items).spacing(8).into()
        };

        let found_text = match self.language {
            AppLanguage::Russian => format!("Найдено: {} треков", self.search_results.len()),
            AppLanguage::English => format!("Found: {} tracks", self.search_results.len()),
        };

        scrollable(
            column![
                text(title_text).size(26),
                search_row,
                Space::new().height(Length::Fixed(5.0)),
                row![
                    text(found_text).size(15),
                    Space::new().width(Length::Fill),
                    self.view_sort_bar(),
                ].align_y(Alignment::Center),
                Space::new().height(Length::Fixed(5.0)),
                results_view,
            ]
            .spacing(12)
            .padding(25),
        )
        .into()
    }

    fn view_playlists(&self) -> Element<'_, Message> {
        if let Some(p_idx) = self.selected_playlist_idx {
            if let Some(pl) = self.user_playlists.get(p_idx) {
                let back_text = match self.language {
                    AppLanguage::Russian => "⬅ Назад к плейлистам",
                    AppLanguage::English => "⬅ Back to Playlists",
                };
                let meta_text = match self.language {
                    AppLanguage::Russian => format!("(Автор: {} • Всего: {})", pl.author, pl.track_count),
                    AppLanguage::English => format!("(Author: {} • Total: {})", pl.author, pl.track_count),
                };
                let header = row![
                    button(text(back_text)).on_press(Message::BackToPlaylists),
                    text(&pl.title).size(24),
                    text(meta_text).size(13),
                    Space::new().width(Length::Fill),
                    self.view_sort_bar(),
                ]
                .spacing(15)
                .align_y(Alignment::Center);

                let sorted_playlist_tracks = self.apply_sorting(&self.playlist_tracks);

                let track_list: Element<'_, Message> = if self.is_loading_playlist {
                    let loading_text = match self.language {
                        AppLanguage::Russian => "⏳ Загрузка списка треков с SoundCloud...",
                        AppLanguage::English => "⏳ Loading tracks from SoundCloud...",
                    };
                    text(loading_text).size(15).into()
                } else if sorted_playlist_tracks.is_empty() {
                    let empty_text = match self.language {
                        AppLanguage::Russian => "В этом плейлисте пока нет треков.",
                        AppLanguage::English => "No tracks in this playlist yet.",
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
                ).into();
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
            let list: Vec<Element<'_, Message>> = sorted_likes
                .iter()
                .enumerate()
                .map(|(idx, track)| {
                    self.view_track_item(
                        track,
                        idx,
                        TrackContextSource::Likes { track_idx: idx },
                        ActiveQueueSource::Likes,
                        None,
                    )
                })
                .collect();

            column(list).spacing(8).into()
        };

        let total_likes_text = match self.language {
            AppLanguage::Russian => format!("Всего лайков: {}", self.user_likes.len()),
            AppLanguage::English => format!("Total likes: {}", self.user_likes.len()),
        };
        let refresh_text = match self.language {
            AppLanguage::Russian => "🔄 Обновить",
            AppLanguage::English => "🔄 Refresh",
        };

        scrollable(
            column![
                text(title_text).size(26),
                row![
                    text(total_likes_text).size(15),
                    Space::new().width(Length::Fill),
                    self.view_sort_bar(),
                    button(text(refresh_text)).on_press(Message::SyncAccount),
                ].spacing(10).align_y(Alignment::Center),
                Space::new().height(Length::Fixed(10.0)),
                content,
            ]
            .spacing(12)
            .padding(25),
        )
        .into()
    }

    fn view_profile(&self) -> Element<'_, Message> {
        let title_text = match self.language {
            AppLanguage::Russian => "Мой SoundCloud Аккаунт",
            AppLanguage::English => "My SoundCloud Account",
        };

        let content = if let Some(ref p) = self.profile {
            let not_set_text = match self.language {
                AppLanguage::Russian => "Не указано",
                AppLanguage::English => "Not specified",
            };
            let user_line = match self.language {
                AppLanguage::Russian => format!("Имя пользователя: {}", p.username),
                AppLanguage::English => format!("Username: {}", p.username),
            };
            let name_line = match self.language {
                AppLanguage::Russian => format!("Полное имя: {}", p.full_name.as_deref().unwrap_or(not_set_text)),
                AppLanguage::English => format!("Full name: {}", p.full_name.as_deref().unwrap_or(not_set_text)),
            };
            let likes_line = match self.language {
                AppLanguage::Russian => format!("Всего любимых треков (Likes): {}", p.likes_count),
                AppLanguage::English => format!("Total liked tracks (Likes): {}", p.likes_count),
            };
            let playlists_line = match self.language {
                AppLanguage::Russian => format!("Сохраненных плейлистов: {}", p.playlist_likes_count),
                AppLanguage::English => format!("Saved playlists: {}", p.playlist_likes_count),
            };
            let sync_btn_text = match self.language {
                AppLanguage::Russian => "🔄 Синхронизировать аккаунт",
                AppLanguage::English => "🔄 Sync Account",
            };

            column![
                text(title_text).size(26),
                container(
                    column![
                        text(user_line).size(20),
                        text(format!("User ID: {}", p.id)).size(14),
                        text(name_line).size(14),
                        text(likes_line).size(14),
                        text(playlists_line).size(14),
                    ]
                    .spacing(8)
                    .padding(15)
                )
                .style(container::bordered_box),
                button(text(sync_btn_text))
                    .padding(10)
                    .on_press(Message::SyncAccount),
            ]
            .spacing(12)
        } else {
            let loading_text = match self.language {
                AppLanguage::Russian => "Загрузка данных аккаунта...",
                AppLanguage::English => "Loading account data...",
            };
            let load_btn_text = match self.language {
                AppLanguage::Russian => "🔄 Загрузить профиль",
                AppLanguage::English => "🔄 Load Profile",
            };
            column![
                text(title_text).size(26),
                text(loading_text).size(14),
                button(text(load_btn_text))
                    .padding(8)
                    .on_press(Message::SyncAccount),
            ]
            .spacing(15)
        };

        scrollable(content.padding(25)).into()
    }

    fn view_settings(&self) -> Element<'_, Message> {
        let title_text = match self.language {
            AppLanguage::Russian => "Настройки SoundCloud",
            AppLanguage::English => "SoundCloud Settings",
        };

        let lang_section_title = match self.language {
            AppLanguage::Russian => "🌐 Язык интерфейса / Interface Language",
            AppLanguage::English => "🌐 Interface Language / Язык интерфейса",
        };

        let lang_section = container(
            row![
                text(lang_section_title).size(15),
                Space::new().width(Length::Fill),
                pick_list(
                    &AppLanguage::ALL[..],
                    Some(&self.language),
                    Message::LanguageChanged,
                )
                .text_size(14)
                .padding(6),
            ]
            .align_y(Alignment::Center)
        )
        .style(container::bordered_box)
        .padding(12);

        let not_found_text = match self.language {
            AppLanguage::Russian => "Не обнаружен",
            AppLanguage::English => "Not detected",
        };
        let browser_name = if self.browser_session.browser_name.is_empty() {
            not_found_text.to_string()
        } else {
            self.browser_session.browser_name.clone()
        };

        let dd_text = if self.browser_session.has_datadome {
            match self.language {
                AppLanguage::Russian => "🛡️ DataDome Bypass: Активен (CloudFront пройден ✔)",
                AppLanguage::English => "🛡️ DataDome Bypass: Active (CloudFront bypassed ✔)",
            }
        } else {
            match self.language {
                AppLanguage::Russian => "⚠️ DataDome Bypass: Не найден (откройте soundcloud.com в браузере)",
                AppLanguage::English => "⚠️ DataDome Bypass: Not found (open soundcloud.com in browser)",
            }
        };

        let browser_section_title = match self.language {
            AppLanguage::Russian => "🌐 Автосинхронизация сессии из браузера",
            AppLanguage::English => "🌐 Browser Session Auto-Sync",
        };
        let sync_now_text = match self.language {
            AppLanguage::Russian => "🔄 Синхронизировать сейчас",
            AppLanguage::English => "🔄 Sync Now",
        };
        let browser_label = match self.language {
            AppLanguage::Russian => format!("Браузер: {}", browser_name),
            AppLanguage::English => format!("Browser: {}", browser_name),
        };

        let browser_section = container(
            column![
                row![
                    text(browser_section_title).size(16),
                    Space::new().width(Length::Fill),
                    button(text(sync_now_text))
                        .padding(7)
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
            AppLanguage::Russian => "Использовать SOCKS5 Прокси / VPN (Hiddify)",
            AppLanguage::English => "Use SOCKS5 Proxy / VPN (Hiddify)",
        };
        let proxy_section = column![
            row![
                text(proxy_title).size(15),
                Space::new().width(Length::Fill),
                checkbox(self.proxy_enabled)
                    .on_toggle(Message::ProxyToggled),
            ]
            .align_y(Alignment::Center),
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
            AppLanguage::Russian => "💾 Сохранить и обновить",
            AppLanguage::English => "💾 Save & Refresh",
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

        let track_info = row![
            text("🎵").size(28),
            column![
                text(track_title).size(15),
                text(track_artist).size(12),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .width(Length::Fixed(280.0));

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

        let buttons_row = row![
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

async fn download_audio_bytes(
    url: String,
    info: PlayingTrackInfo,
    proxy_url: Option<String>,
) -> Result<(PlayingTrackInfo, Bytes), String> {
    println!("[STREAM START] Скачивание аудиопотока: {}", url);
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
    let resp = client.get(&url).header("User-Agent", "Mozilla/5.0").send().await.map_err(|e| format!("Stream network error: {}", e))?;
    
    println!("[STREAM RESPONSE] HTTP Status: {} (за {:?})", resp.status(), start.elapsed());
    
    if resp.status().is_success() {
        let bytes = resp.bytes().await.map_err(|e| format!("Stream bytes error: {}", e))?;
        println!("[STREAM DONE] Загружено {} байт", bytes.len());
        Ok((info, bytes))
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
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
