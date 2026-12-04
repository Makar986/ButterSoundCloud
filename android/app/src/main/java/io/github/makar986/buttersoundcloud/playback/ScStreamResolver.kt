package io.github.makar986.buttersoundcloud.playback

import android.net.Uri
import androidx.core.net.toUri
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.datasource.cache.Cache
import androidx.media3.datasource.cache.CacheKeyFactory
import androidx.media3.datasource.cache.ContentMetadata
import io.github.makar986.buttersoundcloud.data.SoundCloudApi
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap

/**
 * sc://track/<id> → прямой URL. Аналог get_stream_url + audio_cache из десктопа:
 *  - progressive (mp3) кэшируется под стабильным ключом "sc-<id>": полностью
 *    закэшированный трек играет без сети и без запроса к API;
 *  - HLS: плейлист всегда свежий, сегменты кэшируются по URL без подписи (см. [cacheKeyFactory]).
 * Вызывается на потоке загрузчика ExoPlayer, блокирующие запросы допустимы.
 */
class ScStreamResolver(
    private val api: SoundCloudApi,
    private val cache: Cache,
) : ResolvingDataSource.Resolver {

    private data class Resolved(val uri: Uri, val at: Long)
    private val resolved = ConcurrentHashMap<Long, Resolved>()

    override fun resolveDataSpec(dataSpec: DataSpec): DataSpec {
        val uri = dataSpec.uri
        if (uri.scheme != TrackMedia.SCHEME) return dataSpec

        val id = uri.lastPathSegment?.toLongOrNull() ?: throw IOException("Bad track uri $uri")
        val hls = uri.getQueryParameter("hls") == "1"

        if (!hls) {
            val key = progressiveKey(id)
            val len = ContentMetadata.getContentLength(cache.getContentMetadata(key))
            if (len > 0 && cache.isCached(key, 0, len)) {
                return dataSpec.buildUpon().setKey(key).build()
            }
            return dataSpec.buildUpon().setUri(directUrl(id, uri)).setKey(key).build()
        }
        // Ключ плейлиста — полный подписанный URL: иначе [cacheKeyFactory] срезал бы подпись,
        // и при следующем запуске из кэша достался бы старый m3u8 с протухшими ссылками.
        val playlist = directUrl(id, uri)
        return dataSpec.buildUpon().setUri(playlist).setKey(playlist.toString()).build()
    }

    private fun directUrl(id: Long, uri: Uri): Uri {
        val now = System.currentTimeMillis()
        resolved[id]?.let { if (now - it.at < TTL_MS) return it.uri }
        val url = try {
            api.resolveStream(id, uri.getQueryParameter("tu"), uri.getQueryParameter("ta"))
        } catch (e: Exception) {
            throw IOException("Stream resolve failed for $id: ${e.message}", e)
        }
        return url.toUri().also { resolved[id] = Resolved(it, now) }
    }

    companion object {
        private const val TTL_MS = 3 * 60 * 1000L

        fun progressiveKey(id: Long) = "sc-$id"

        /** CloudFront-подписанные URL сегментов меняются при каждом резолве — убираем подпись из ключа. */
        val cacheKeyFactory = CacheKeyFactory { spec ->
            spec.key ?: spec.uri.let { u ->
                val q = u.encodedQuery
                if (q != null && (q.contains("Policy=") || q.contains("Signature="))) {
                    u.buildUpon().clearQuery().build().toString()
                } else u.toString()
            }
        }
    }
}
