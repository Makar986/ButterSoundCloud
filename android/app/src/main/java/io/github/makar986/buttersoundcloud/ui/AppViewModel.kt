package io.github.makar986.buttersoundcloud.ui

import android.app.Application
import android.content.ComponentName
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.CookieManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import io.github.makar986.buttersoundcloud.ButterApp
import io.github.makar986.buttersoundcloud.R
import io.github.makar986.buttersoundcloud.data.ApiException
import io.github.makar986.buttersoundcloud.data.Lyrics
import io.github.makar986.buttersoundcloud.data.LyricsVariant
import io.github.makar986.buttersoundcloud.data.Playlist
import io.github.makar986.buttersoundcloud.data.Track
import io.github.makar986.buttersoundcloud.data.UserProfile
import io.github.makar986.buttersoundcloud.playback.PlaybackService
import io.github.makar986.buttersoundcloud.playback.TrackMedia
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

enum class Tab { SEARCH, PLAYLISTS, LIKES, PROFILE, SETTINGS }
enum class SortMode { DEFAULT, TITLE, ARTIST, DURATION }
enum class LoginMode { SIGN_IN, REFRESH }

/** Простое состояние загрузки списка. */
data class Remote<T>(val data: T? = null, val loading: Boolean = false, val error: String? = null)

data class QueueEntry(val index: Int, val title: String, val artist: String)

data class PlayerUi(
    val connected: Boolean = false,
    val mediaId: String? = null,
    val title: String = "",
    val artist: String = "",
    val artworkUri: Uri? = null,
    val permalink: String? = null,
    val isPreview: Boolean = false,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val positionMs: Long = 0,
    val durationMs: Long = 0,
    val repeatMode: Int = Player.REPEAT_MODE_ALL,
    val shuffle: Boolean = false,
    val queue: List<QueueEntry> = emptyList(),
    val currentIndex: Int = -1,
)

sealed interface LyricsUi {
    data object Idle : LyricsUi
    data object Loading : LyricsUi
    data object NotFound : LyricsUi
    data class Loaded(val variants: List<LyricsVariant>, val index: Int, val online: Boolean) : LyricsUi {
        val current get() = variants[index]
    }
}

class AppViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as ButterApp
    private val prefs = app.prefs
    private val api = app.api

    private fun str(id: Int, vararg args: Any) = app.getString(id, *args)

    // ------------------------------------------------------------------ UI state
    var tab by mutableStateOf(Tab.SEARCH)
    var playerExpanded by mutableStateOf(false)
    var loginMode by mutableStateOf<LoginMode?>(null)

    var query by mutableStateOf("")
    var search by mutableStateOf(Remote<List<Track>>())
        private set

    var likes by mutableStateOf(Remote<List<Track>>())
        private set
    var likesFilter by mutableStateOf("")
    var likesSort by mutableStateOf(SortMode.DEFAULT)

    var playlists by mutableStateOf(Remote<List<Playlist>>())
        private set
    var openPlaylist by mutableStateOf<Playlist?>(null)
        private set
    var playlistTracks by mutableStateOf(Remote<List<Track>>())
        private set

    var profile by mutableStateOf<UserProfile?>(null)
        private set
    var accountBusy by mutableStateOf(false)
        private set

    /** ID лайкнутых треков текущего пользователя (только если вошли сами). */
    val likedIds = mutableStateMapOf<Long, Boolean>()

    var player by mutableStateOf(PlayerUi())
        private set
    var lyrics by mutableStateOf<LyricsUi>(LyricsUi.Idle)
        private set
    var lyricsVisible by mutableStateOf(false)

    var cacheSizeMb by mutableStateOf(0.0)
        private set

    private val messages = Channel<String>(Channel.BUFFERED)
    val messageFlow = messages.receiveAsFlow()
    private fun toast(msg: String) { messages.trySend(msg) }

    /** Счётчик для Compose: prefs не наблюдаемы, а этот state меняется при каждой смене аккаунта. */
    private var accountVersion by mutableStateOf(0)
    val isLoggedIn get() = accountVersion.let { prefs.oauthToken.isNotBlank() && prefs.userIsMe }
    val hasUser get() = accountVersion.let { prefs.userId.isNotBlank() }
    val savedToken: String get() = accountVersion.let { prefs.oauthToken }
    var proxyEnabled by mutableStateOf(prefs.proxyEnabled)
        private set
    var proxyUrl by mutableStateOf(prefs.proxyUrl)
        private set

    /** Все когда-либо загруженные треки по id — чтобы по mediaId найти полный Track. */
    private val known = HashMap<Long, Track>()
    private fun remember(list: List<Track>) = list.also { l -> l.forEach { known[it.id] = it } }
    fun currentTrack(): Track? = player.mediaId?.toLongOrNull()?.let(known::get)

    // ------------------------------------------------------------------ player connection
    private var controller: MediaController? = null
    private val controllerFuture = MediaController.Builder(
        app, SessionToken(app, ComponentName(app, PlaybackService::class.java))
    ).buildAsync()

    private val playerListener = object : Player.Listener {
        override fun onEvents(p: Player, events: Player.Events) = syncPlayer()
        override fun onPlayerError(error: androidx.media3.common.PlaybackException) =
            toast(str(R.string.playback_error, error.cause?.message ?: error.errorCodeName))
    }

    init {
        controllerFuture.addListener({
            controller = runCatching { controllerFuture.get() }.getOrNull()?.also {
                it.addListener(playerListener)
                syncPlayer()
            }
        }, ContextCompat.getMainExecutor(app))

        viewModelScope.launch {
            while (isActive) {
                delay(250)
                val c = controller ?: continue
                if (c.isPlaying) player = player.copy(positionMs = c.currentPosition, durationMs = c.durationOrZero())
            }
        }
        reloadAccount()
    }

    private fun Player.durationOrZero() = duration.takeIf { it > 0 } ?: (mediaMetadata.durationMs ?: 0L)

    private fun syncPlayer() {
        val c = controller ?: return
        val item = c.currentMediaItem
        val md = c.mediaMetadata
        val extras = md.extras ?: item?.mediaMetadata?.extras
        val prevId = player.mediaId
        val queue = (0 until c.mediaItemCount).map { i ->
            val m = c.getMediaItemAt(i).mediaMetadata
            QueueEntry(i, m.title?.toString().orEmpty(), m.artist?.toString().orEmpty())
        }
        player = PlayerUi(
            connected = true,
            mediaId = item?.mediaId,
            title = md.title?.toString().orEmpty(),
            artist = md.artist?.toString().orEmpty(),
            artworkUri = md.artworkUri,
            permalink = extras?.getString(TrackMedia.EXTRA_PERMALINK),
            isPreview = extras?.getBoolean(TrackMedia.EXTRA_PREVIEW) == true,
            isPlaying = c.isPlaying,
            isBuffering = c.playbackState == Player.STATE_BUFFERING,
            positionMs = c.currentPosition,
            durationMs = c.durationOrZero(),
            repeatMode = c.repeatMode,
            shuffle = c.shuffleModeEnabled,
            queue = queue,
            currentIndex = c.currentMediaItemIndex,
        )
        if (prevId != player.mediaId) {
            lyrics = LyricsUi.Idle
            if (lyricsVisible) loadLyrics()
        }
    }

    override fun onCleared() {
        controller?.removeListener(playerListener)
        MediaController.releaseFuture(controllerFuture)
    }

    fun playTracks(tracks: List<Track>, startIndex: Int, shuffle: Boolean = false) {
        val c = controller ?: return
        if (tracks.isEmpty()) return
        remember(tracks)
        c.shuffleModeEnabled = shuffle || c.shuffleModeEnabled
        c.setMediaItems(tracks.map(TrackMedia::toMediaItem), if (shuffle) (tracks.indices).random() else startIndex, 0L)
        c.prepare()
        c.play()
    }

    fun playNext(t: Track) {
        val c = controller ?: return
        remember(listOf(t))
        if (c.mediaItemCount == 0) return playTracks(listOf(t), 0)
        c.addMediaItem(c.currentMediaItemIndex + 1, TrackMedia.toMediaItem(t))
        toast(str(R.string.added_to_queue))
    }

    fun addToQueue(t: Track) {
        val c = controller ?: return
        remember(listOf(t))
        if (c.mediaItemCount == 0) return playTracks(listOf(t), 0)
        c.addMediaItem(TrackMedia.toMediaItem(t))
        toast(str(R.string.added_to_queue))
    }

    fun togglePlay() = controller?.run {
        if (playbackState == Player.STATE_IDLE) prepare()
        if (isPlaying) pause() else play()
    }
    fun next() = controller?.seekToNext()
    fun previous() = controller?.seekToPrevious()
    fun seekTo(ms: Long) {
        controller?.seekTo(ms)
        player = player.copy(positionMs = ms)
    }
    fun jumpToQueue(index: Int) = controller?.run { seekToDefaultPosition(index); play() }
    fun removeFromQueue(index: Int) = controller?.removeMediaItem(index)
    fun toggleShuffle() = controller?.run { shuffleModeEnabled = !shuffleModeEnabled }
    fun cycleRepeat() = controller?.run {
        // Тот же порядок, что RepeatMode::next на десктопе: All → One → Off
        repeatMode = when (repeatMode) {
            Player.REPEAT_MODE_ALL -> Player.REPEAT_MODE_ONE
            Player.REPEAT_MODE_ONE -> Player.REPEAT_MODE_OFF
            else -> Player.REPEAT_MODE_ALL
        }
    }

    // ------------------------------------------------------------------ data loading
    private fun <T> load(set: (Remote<T>) -> Unit, current: Remote<T>, block: suspend () -> T): Job {
        set(current.copy(loading = true, error = null))
        return viewModelScope.launch {
            val r = runCatching { withContext(Dispatchers.IO) { block() } }
            set(r.fold({ Remote(it) }, { Remote(current.data, error = it.message ?: it.toString()) }))
        }
    }

    private var searchJob: Job? = null
    fun runSearch() {
        val q = query.trim()
        if (q.isEmpty()) return
        searchJob?.cancel()
        searchJob = load({ search = it }, search) { remember(api.search(q)) }
    }

    fun reloadLikes() {
        if (!hasUser) return
        val uid = prefs.userId
        load({ r ->
            likes = r
            if (prefs.userIsMe && r.data != null) {
                likedIds.clear(); r.data.forEach { likedIds[it.id] = true }
            }
        }, likes) { remember(api.likes(uid)) }
    }

    fun reloadPlaylists() {
        if (!hasUser) return
        val uid = prefs.userId
        load({ playlists = it }, playlists) { api.playlists(uid) }
    }

    fun openPlaylist(p: Playlist?) {
        openPlaylist = p
        playlistTracks = Remote()
        if (p != null) load({ playlistTracks = it }, playlistTracks) { remember(api.playlistTracks(p.id)) }
    }

    fun visibleLikes(): List<Track> {
        val all = likes.data ?: return emptyList()
        val f = likesFilter.trim()
        val filtered = if (f.isEmpty()) all else all.filter { it.title.contains(f, true) || it.artist.contains(f, true) }
        return when (likesSort) {
            SortMode.DEFAULT -> filtered
            SortMode.TITLE -> filtered.sortedBy { it.title.lowercase() }
            SortMode.ARTIST -> filtered.sortedBy { it.artist.lowercase() }
            SortMode.DURATION -> filtered.sortedBy { it.durationMs }
        }
    }

    // ------------------------------------------------------------------ account / auth
    private fun reloadAccount() {
        accountVersion++
        profile = null
        likes = Remote(); playlists = Remote(); likedIds.clear()
        openPlaylist = null
        if (!hasUser) return
        viewModelScope.launch {
            profile = runCatching {
                withContext(Dispatchers.IO) { if (prefs.userIsMe) api.me() else api.user(prefs.userId) }
            }.getOrNull()
        }
        reloadLikes()
        reloadPlaylists()
    }

    /**
     * Завершение входа: токен из WebView-cookie или вставленный вручную.
     * Проверяем его через /me и запоминаем ID — дальше всё как на десктопе.
     */
    fun completeLogin(token: String, webUserAgent: String?) {
        if (accountBusy) return
        accountBusy = true
        viewModelScope.launch {
            val old = prefs.oauthToken
            prefs.oauthToken = token
            val me = runCatching { withContext(Dispatchers.IO) { api.me() } }
            me.onSuccess {
                webUserAgent?.takeIf { ua -> ua.isNotBlank() }?.let { ua -> prefs.webUserAgent = ua }
                prefs.userId = it.id.toString()
                prefs.userIsMe = true
                toast(str(R.string.login_success, it.username))
                reloadAccount()
            }.onFailure {
                prefs.oauthToken = old
                toast(str(R.string.login_failed, it.message ?: "?"))
            }
            accountBusy = false
        }
    }

    fun logout() {
        prefs.clearAccount()
        CookieManager.getInstance().apply { removeAllCookies(null); flush() }
        reloadAccount()
    }

    /** Гостевой режим: только публичные данные, без лайков. */
    fun setPublicProfile(input: String) {
        if (input.isBlank() || accountBusy) return
        accountBusy = true
        viewModelScope.launch {
            runCatching { withContext(Dispatchers.IO) { api.resolveUser(input) } }
                .onSuccess {
                    prefs.oauthToken = ""
                    prefs.userId = it.id.toString()
                    prefs.userIsMe = false
                    reloadAccount()
                }
                .onFailure { toast(str(R.string.error_fmt, it.message ?: "?")) }
            accountBusy = false
        }
    }

    fun toggleLike(t: Track) {
        if (!isLoggedIn) return toast(str(R.string.like_needs_login))
        val wasLiked = likedIds[t.id] == true
        if (wasLiked) likedIds.remove(t.id) else likedIds[t.id] = true
        viewModelScope.launch {
            runCatching { withContext(Dispatchers.IO) { api.setLiked(prefs.userId, t.id, !wasLiked) } }
                .onSuccess {
                    toast(str(if (wasLiked) R.string.unliked_ok else R.string.liked_ok))
                    likes.data?.let { list ->
                        likes = likes.copy(data = if (wasLiked) list.filter { it.id != t.id } else listOf(t) + list)
                    }
                }
                .onFailure { e ->
                    if (wasLiked) likedIds[t.id] = true else likedIds.remove(t.id)
                    toast(if ((e as? ApiException)?.isDataDome == true) str(R.string.datadome_blocked) else str(R.string.error_fmt, e.message ?: "?"))
                }
        }
    }

    fun setProxy(enabled: Boolean, url: String) {
        prefs.proxyEnabled = enabled
        prefs.proxyUrl = url
        proxyEnabled = enabled
        proxyUrl = prefs.proxyUrl
    }

    // ------------------------------------------------------------------ cache
    fun refreshCacheSize() {
        viewModelScope.launch(Dispatchers.IO) { cacheSizeMb = app.audioCache.cacheSpace / 1024.0 / 1024.0 }
    }

    fun clearCache() {
        viewModelScope.launch(Dispatchers.IO) {
            val cache = app.audioCache
            cache.keys.toList().forEach { runCatching { cache.removeResource(it) } }
            cacheSizeMb = cache.cacheSpace / 1024.0 / 1024.0
        }
    }

    // ------------------------------------------------------------------ lyrics
    private val lyricsDir get() = app.filesDir

    fun loadLyrics() {
        val id = player.mediaId?.toLongOrNull() ?: return
        val title = player.title
        val artist = player.artist
        val durSec = (player.durationMs / 1000).toInt().takeIf { it > 0 }
        lyrics = LyricsUi.Loading
        viewModelScope.launch {
            val saved = withContext(Dispatchers.IO) { Lyrics.load(lyricsDir, id) }
            if (saved != null) {
                lyrics = LyricsUi.Loaded(listOf(saved), 0, online = false)
                return@launch
            }
            val found = withContext(Dispatchers.IO) { Lyrics.fetch(title, artist, durSec, prefs.activeProxy()) }
            if (player.mediaId != id.toString()) return@launch
            lyrics = if (found.isEmpty()) LyricsUi.NotFound else LyricsUi.Loaded(found, 0, online = true).also { save(id, found[0]) }
        }
    }

    fun nextLyricsVariant() {
        val cur = lyrics as? LyricsUi.Loaded ?: return
        val id = player.mediaId?.toLongOrNull() ?: return
        if (!cur.online) {
            val (title, artist) = player.title to player.artist
            viewModelScope.launch {
                val found = withContext(Dispatchers.IO) { Lyrics.fetch(title, artist, null, prefs.activeProxy()) }
                val merged = cur.variants + found.filter { f -> cur.variants.none { it.lines == f.lines } }
                val idx = if (merged.size > 1) 1 else 0
                lyrics = LyricsUi.Loaded(merged, idx, online = true)
                save(id, merged[idx])
            }
            return
        }
        val idx = (cur.index + 1) % cur.variants.size
        lyrics = cur.copy(index = idx)
        save(id, cur.variants[idx])
    }

    fun searchLyrics(q: String) {
        val id = player.mediaId?.toLongOrNull() ?: return
        if (q.isBlank()) return
        lyrics = LyricsUi.Loading
        viewModelScope.launch {
            val found = withContext(Dispatchers.IO) { Lyrics.search(q, prefs.activeProxy()) }
            lyrics = if (found.isEmpty()) LyricsUi.NotFound else LyricsUi.Loaded(found, 0, online = true).also { save(id, found[0]) }
        }
    }

    fun importLyrics(uri: Uri) {
        val id = player.mediaId?.toLongOrNull() ?: return
        viewModelScope.launch {
            val v = withContext(Dispatchers.IO) {
                runCatching {
                    val cr = app.contentResolver
                    val name = cr.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                        if (it.moveToFirst()) it.getString(0) else null
                    } ?: "lyrics"
                    val text = cr.openInputStream(uri)!!.use { it.readBytes().decodeToString() }
                    Lyrics.parseImported(text, name)
                }.getOrNull()
            }
            if (v == null) return@launch toast(str(R.string.lyrics_not_found))
            lyrics = LyricsUi.Loaded(listOf(v), 0, online = false)
            save(id, v)
        }
    }

    private fun save(id: Long, v: LyricsVariant) {
        viewModelScope.launch(Dispatchers.IO) { runCatching { Lyrics.save(lyricsDir, id, v) } }
    }
}
