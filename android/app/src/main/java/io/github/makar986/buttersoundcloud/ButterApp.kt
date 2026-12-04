package io.github.makar986.buttersoundcloud

import android.app.Application
import android.webkit.CookieManager
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import io.github.makar986.buttersoundcloud.data.Prefs
import io.github.makar986.buttersoundcloud.data.SoundCloudApi
import java.io.File

class ButterApp : Application() {
    lateinit var prefs: Prefs
        private set
    lateinit var api: SoundCloudApi
        private set

    /** Один экземпляр на процесс (SimpleCache запрещает два на одну папку). */
    val audioCache: SimpleCache by lazy {
        SimpleCache(
            File(cacheDir, "audio"),
            LeastRecentlyUsedCacheEvictor(CACHE_LIMIT_BYTES),
            StandaloneDatabaseProvider(this),
        )
    }

    override fun onCreate() {
        super.onCreate()
        prefs = Prefs(this)
        api = SoundCloudApi(prefs) {
            runCatching { CookieManager.getInstance().getCookie("https://soundcloud.com") }.getOrNull()
        }
    }

    companion object {
        const val CACHE_LIMIT_BYTES = 512L * 1024 * 1024
    }
}
