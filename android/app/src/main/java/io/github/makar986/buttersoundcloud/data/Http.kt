package io.github.makar986.buttersoundcloud.data

import okhttp3.OkHttpClient
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URI
import java.util.concurrent.TimeUnit

object Http {
    const val DEFAULT_UA =
        "Mozilla/5.0 (Linux; Android 14; Mobile) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36"

    /** Мобильный UA редиректит soundcloud.com → m.soundcloud.com, где нет бандлов с client_id. */
    const val DESKTOP_UA = "Mozilla/5.0 (X11; Linux x86_64; rv:153.0) Gecko/20100101 Firefox/153.0"

    @Volatile private var cached: Pair<String?, OkHttpClient>? = null

    /** Общий клиент для API и аудио; пересоздаётся при смене прокси. */
    fun client(proxyUrl: String?): OkHttpClient {
        cached?.let { (p, c) -> if (p == proxyUrl) return c }
        synchronized(this) {
            cached?.let { (p, c) -> if (p == proxyUrl) return c }
            val b = OkHttpClient.Builder()
                .connectTimeout(15, TimeUnit.SECONDS)
                .readTimeout(30, TimeUnit.SECONDS)
            parseProxy(proxyUrl)?.let { b.proxy(it) }
            val c = b.build()
            cached = proxyUrl to c
            return c
        }
    }

    /** socks5://, socks5h://, socks:// → SOCKS; http(s):// → HTTP. */
    fun parseProxy(url: String?): Proxy? {
        if (url.isNullOrBlank()) return null
        return runCatching {
            val u = URI(url.trim())
            val type = when (u.scheme?.lowercase()) {
                "socks", "socks4", "socks5", "socks5h" -> Proxy.Type.SOCKS
                "http", "https" -> Proxy.Type.HTTP
                else -> return null
            }
            val port = if (u.port > 0) u.port else if (type == Proxy.Type.SOCKS) 1080 else 8080
            // Адрес самого прокси резолвится при подключении (не на главном потоке).
            // Для SOCKS OkHttp передаёт имя хоста назначения прокси — DNS удалённый, как socks5h.
            Proxy(type, InetSocketAddress.createUnresolved(u.host, port))
        }.getOrNull()
    }
}
