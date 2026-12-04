package io.github.makar986.buttersoundcloud.playback

import android.app.PendingIntent
import android.content.Intent
import android.util.Log
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import io.github.makar986.buttersoundcloud.ButterApp
import io.github.makar986.buttersoundcloud.data.Http
import io.github.makar986.buttersoundcloud.ui.MainActivity
import okhttp3.Call

/**
 * Фоновое воспроизведение: уведомление, экран блокировки, гарнитура, Android Auto/часы —
 * всё это Media3 даёт через MediaSession. На десктопе роль играл rodio + ffmpeg;
 * здесь ExoPlayer сам умеет HLS, ffmpeg не нужен.
 */
class PlaybackService : MediaSessionService() {

    private var session: MediaSession? = null

    override fun onCreate() {
        super.onCreate()
        val app = application as ButterApp
        val prefs = app.prefs

        // Прокси читается на каждый запрос, поэтому смена в настройках применяется без перезапуска.
        val callFactory = Call.Factory { request -> Http.client(prefs.activeProxy()).newCall(request) }
        val httpFactory = OkHttpDataSource.Factory(callFactory)
            .setUserAgent(Http.DEFAULT_UA)
        val cacheFactory = CacheDataSource.Factory()
            .setCache(app.audioCache)
            .setUpstreamDataSourceFactory(httpFactory)
            .setCacheKeyFactory(ScStreamResolver.cacheKeyFactory)
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
        val dataSourceFactory = ResolvingDataSource.Factory(cacheFactory, ScStreamResolver(app.api, app.audioCache))

        val player = ExoPlayer.Builder(this)
            .setMediaSourceFactory(DefaultMediaSourceFactory(this).setDataSourceFactory(dataSourceFactory))
            .setAudioAttributes(
                AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(),
                /* handleAudioFocus = */ true,
            )
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()
            .apply {
                repeatMode = prefs.repeatMode
                shuffleModeEnabled = prefs.shuffle
            }

        player.addListener(object : Player.Listener {
            private var consecutiveErrors = 0

            override fun onPlayerError(error: PlaybackException) {
                Log.w(TAG, "playback error: ${error.errorCodeName}", error)
                // Как на десктопе: недоступный трек (регион, удалён) не должен останавливать очередь.
                if (++consecutiveErrors <= 5 && player.hasNextMediaItem()) {
                    player.seekToNextMediaItem()
                    player.prepare()
                    player.play()
                }
            }

            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (isPlaying) consecutiveErrors = 0
            }

            override fun onRepeatModeChanged(repeatMode: Int) { prefs.repeatMode = repeatMode }
            override fun onShuffleModeEnabledChanged(enabled: Boolean) { prefs.shuffle = enabled }
        })

        val openApp = PendingIntent.getActivity(
            this, 0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        session = MediaSession.Builder(this, player)
            .setSessionActivity(openApp)
            .setCallback(object : MediaSession.Callback {
                override fun onAddMediaItems(
                    mediaSession: MediaSession,
                    controller: MediaSession.ControllerInfo,
                    mediaItems: MutableList<MediaItem>,
                ): ListenableFuture<MutableList<MediaItem>> =
                    Futures.immediateFuture(mediaItems.map(TrackMedia::restore).toMutableList())
            })
            .build()
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    override fun onTaskRemoved(rootIntent: Intent?) {
        val player = session?.player
        if (player == null || !player.playWhenReady || player.mediaItemCount == 0) {
            stopSelf()
        }
    }

    override fun onDestroy() {
        session?.run {
            player.release()
            release()
        }
        session = null
        super.onDestroy()
    }

    private companion object {
        const val TAG = "PlaybackService"
    }
}
