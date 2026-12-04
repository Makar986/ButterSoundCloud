package io.github.makar986.buttersoundcloud.playback

import android.net.Uri
import android.os.Bundle
import androidx.core.net.toUri
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.MimeTypes
import io.github.makar986.buttersoundcloud.data.ArtSize
import io.github.makar986.buttersoundcloud.data.Track

/**
 * Трек кладётся в очередь с URI вида sc://track/<id>?tu=…&ta=…&hls=1.
 * Прямой URL потока получается лениво в [ScStreamResolver] прямо перед загрузкой:
 * ссылки SoundCloud живут недолго, и резолвить всю очередь заранее бессмысленно.
 */
object TrackMedia {
    const val SCHEME = "sc"
    const val EXTRA_HLS = "hls"
    const val EXTRA_PERMALINK = "permalink"
    const val EXTRA_PREVIEW = "preview"

    fun uri(t: Track): Uri = Uri.Builder()
        .scheme(SCHEME).authority("track").appendPath(t.id.toString())
        .apply {
            t.transcodingUrl?.let { appendQueryParameter("tu", it) }
            t.trackAuthorization?.let { appendQueryParameter("ta", it) }
        }
        .appendQueryParameter("hls", if (t.isHls) "1" else "0")
        .build()

    fun toMediaItem(t: Track): MediaItem {
        val uri = uri(t)
        val extras = Bundle().apply {
            putBoolean(EXTRA_HLS, t.isHls)
            putString(EXTRA_PERMALINK, t.permalinkUrl)
            putBoolean(EXTRA_PREVIEW, t.isRegionRestricted)
        }
        return MediaItem.Builder()
            .setMediaId(t.id.toString())
            .setUri(uri)
            .setMimeType(if (t.isHls) MimeTypes.APPLICATION_M3U8 else null)
            // localConfiguration (uri) вырезается при передаче контроллер → сессия,
            // поэтому дублируем его в requestMetadata и восстанавливаем в сервисе.
            .setRequestMetadata(MediaItem.RequestMetadata.Builder().setMediaUri(uri).setExtras(extras).build())
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(t.title)
                    .setArtist(t.artist)
                    .setArtworkUri(t.artwork(ArtSize.LARGE)?.toUri())
                    .setDurationMs(t.durationMs)
                    .setIsPlayable(true)
                    .setIsBrowsable(false)
                    .setExtras(extras)
                    .build()
            )
            .build()
    }

    /** Вызывается в сервисе для элементов, пришедших от контроллера. */
    fun restore(item: MediaItem): MediaItem {
        val uri = item.requestMetadata.mediaUri ?: return item
        val hls = item.requestMetadata.extras?.getBoolean(EXTRA_HLS) == true
        return item.buildUpon().setUri(uri).setMimeType(if (hls) MimeTypes.APPLICATION_M3U8 else null).build()
    }
}
