package io.github.makar986.buttersoundcloud.data

import android.util.Log
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONArray
import org.json.JSONObject

/**
 * Порт src/soundcloud.rs на Kotlin. Все методы блокирующие — вызывать из Dispatchers.IO
 * или потоков загрузчика ExoPlayer.
 *
 * Отличия от десктопа:
 *  - сессия берётся не из cookie браузеров на диске (на Android это невозможно),
 *    а из встроенной WebView ([cookieProvider]) или вставленного вручную токена;
 *  - OAuth-заголовок отправляется во все запросы api-v2, если токен есть (как делает
 *    веб-клиент): так подписчики Go+ получают полные треки вместо 30-секундных превью.
 */
class SoundCloudApi(
    private val prefs: Prefs,
    private val cookieProvider: () -> String?,
) {
    companion object {
        private const val TAG = "SoundCloudApi"
        const val API = "https://api-v2.soundcloud.com"
        const val FALLBACK_CLIENT_ID = "pJaCCaoD8RMOSFmlbrbYQuyvkjP1fiES"
    }

    @Volatile
    private var clientId: String = prefs.clientId.ifBlank { FALLBACK_CLIENT_ID }

    private val http: OkHttpClient get() = Http.client(prefs.activeProxy())
    private val userAgent: String get() = prefs.webUserAgent.ifBlank { Http.DEFAULT_UA }
    private val token: String? get() = prefs.oauthToken.takeIf { it.isNotBlank() }

    // ---------------------------------------------------------------- client_id

    @Synchronized
    fun refreshClientId(): String {
        val fresh = runCatching { fetchDynamicClientId() }
            .onFailure { Log.w(TAG, "client_id refresh failed: ${it.message}") }
            .getOrNull()
        clientId = fresh ?: FALLBACK_CLIENT_ID
        if (fresh != null) prefs.clientId = fresh
        return clientId
    }

    private fun fetchDynamicClientId(): String {
        val html = plainGet("https://soundcloud.com")
        val scripts = Regex("""https://a-v2\.sndcdn\.com/assets/[^"]+\.js""")
            .findAll(html).map { it.value }.distinct().toList()
        if (scripts.isEmpty()) throw ApiException("No asset scripts on soundcloud.com")
        val re = Regex("""client_id\s*[:=]\s*["']([A-Za-z0-9]{32})["']""")
        for (url in scripts.asReversed()) {
            val js = runCatching { plainGet(url) }.getOrNull() ?: continue
            re.find(js)?.let { return it.groupValues[1] }
        }
        throw ApiException("client_id not found in asset scripts")
    }

    private fun plainGet(url: String): String =
        http.newCall(Request.Builder().url(url).header("User-Agent", Http.DESKTOP_UA).build()).execute().use {
            if (!it.isSuccessful) throw ApiException("HTTP ${it.code} for $url", it.code)
            it.body?.string().orEmpty()
        }

    // ---------------------------------------------------------------- core request

    private fun withClientId(url: String, cid: String): String {
        val u = url.toHttpUrl().newBuilder()
        u.removeAllQueryParameters("client_id")
        u.addQueryParameter("client_id", cid)
        return u.build().toString()
    }

    private fun buildRequest(url: String, auth: Boolean, method: String = "GET", withCookies: Boolean = false): Request {
        val b = Request.Builder().url(url)
            .header("User-Agent", userAgent)
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
        if (auth) token?.let { b.header("Authorization", "OAuth $it") }
        if (withCookies) cookieProvider()?.takeIf { it.isNotBlank() }?.let { b.header("Cookie", it) }
        when (method) {
            "PUT" -> b.put("{}".toRequestBody()).header("Content-Type", "application/json")
            "DELETE" -> b.delete()
        }
        return b.build()
    }

    /**
     * Запрос с автоматическим обновлением client_id при 401 (как в десктопе),
     * а если токен протух — повтор без OAuth, чтобы публичные данные всё равно грузились.
     */
    private fun <T> call(
        url: String,
        auth: Boolean = true,
        method: String = "GET",
        withCookies: Boolean = false,
        parse: (Response) -> T,
    ): T {
        fun exec(cid: String, useAuth: Boolean) =
            http.newCall(buildRequest(withClientId(url, cid), useAuth, method, withCookies)).execute()

        var useAuth = auth && token != null
        var resp = exec(clientId, useAuth)
        if (resp.code == 401) {
            resp.close()
            resp = exec(refreshClientId(), useAuth)
            if (resp.code == 401 && useAuth && method == "GET") {
                resp.close()
                useAuth = false
                resp = exec(clientId, false)
            }
        }
        return resp.use {
            if (!it.isSuccessful) {
                val body = it.body?.string().orEmpty().take(200)
                Log.w(TAG, "HTTP ${it.code} $method $url: $body")
                throw ApiException("HTTP ${it.code}", it.code)
            }
            parse(it)
        }
    }

    private fun json(url: String, auth: Boolean = true): JSONObject =
        call(url, auth) { JSONObject(it.body!!.string()) }

    // ---------------------------------------------------------------- users

    fun me(): UserProfile = parseUser(json("$API/me"))

    fun user(id: String): UserProfile = parseUser(json("$API/users/$id"))

    /** Принимает ID, никнейм или ссылку на профиль. */
    fun resolveUser(input: String): UserProfile {
        val s = input.trim().removeSuffix("/")
        if (s.all { it.isDigit() } && s.isNotEmpty()) return user(s)
        val link = when {
            s.startsWith("http") -> s
            s.contains("soundcloud.com/") -> "https://" + s.substringAfter("://", s)
            else -> "https://soundcloud.com/$s"
        }
        val url = "$API/resolve".toHttpUrl().newBuilder().addQueryParameter("url", link).build().toString()
        val obj = json(url, auth = false)
        if (obj.optString("kind") != "user") throw ApiException("Not a user profile")
        return parseUser(obj)
    }

    private fun parseUser(o: JSONObject) = UserProfile(
        id = o.optLong("id"),
        username = o.optString("username", "?"),
        fullName = o.optStringOrNull("full_name")?.takeIf { it.isNotBlank() },
        avatarUrl = o.optStringOrNull("avatar_url"),
        likesCount = o.optInt("likes_count"),
        playlistLikesCount = o.optInt("playlist_likes_count"),
    )

    // ---------------------------------------------------------------- collections

    fun likes(userId: String, maxPages: Int = 40): List<Track> {
        val out = LinkedHashMap<Long, Track>()
        var next: String? = "$API/users/$userId/likes?limit=50"
        var page = 0
        while (next != null && page < maxPages) {
            page++
            val obj = json(next)
            var added = 0
            obj.optJSONArray("collection")?.forEachObject { item ->
                val t = parseTrack(item.optJSONObject("track") ?: item) ?: return@forEachObject
                if (out.putIfAbsent(t.id, t) == null) added++
            }
            if (added == 0) break
            next = obj.optStringOrNull("next_href")
        }
        return out.values.toList()
    }

    fun playlists(userId: String): List<Playlist> {
        val out = LinkedHashMap<Long, Playlist>()
        for (start in listOf("$API/users/$userId/playlist_likes?limit=50", "$API/users/$userId/playlists?limit=50")) {
            var next: String? = start
            var guard = 0
            while (next != null && guard++ < 20) {
                val obj = runCatching { json(next!!) }.getOrNull() ?: break
                obj.optJSONArray("collection")?.forEachObject { item ->
                    val p = parsePlaylist(item.optJSONObject("playlist") ?: item) ?: return@forEachObject
                    out.putIfAbsent(p.id, p)
                }
                next = obj.optStringOrNull("next_href")
            }
        }
        return out.values.toList()
    }

    fun playlistTracks(playlistId: Long): List<Track> {
        val obj = json("$API/playlists/$playlistId")
        val ordered = mutableListOf<Long>()
        val full = HashMap<Long, Track>()
        obj.optJSONArray("tracks")?.forEachObject { item ->
            val id = item.optLong("id")
            ordered += id
            parseTrack(item)?.let { full[id] = it }
        }
        // Для плейлистов > ~5 треков SoundCloud отдаёт только id — догружаем пачками по 50.
        ordered.filter { it !in full }.chunked(50).forEach { chunk ->
            val arr = call("$API/tracks?ids=${chunk.joinToString(",")}") { JSONArray(it.body!!.string()) }
            arr.forEachObject { item -> parseTrack(item)?.let { full[it.id] = it } }
        }
        return ordered.mapNotNull { full[it] }
    }

    fun search(query: String): List<Track> {
        val url = "$API/search/tracks".toHttpUrl().newBuilder()
            .addQueryParameter("q", query).addQueryParameter("limit", "40").build().toString()
        val out = mutableListOf<Track>()
        json(url).optJSONArray("collection")?.forEachObject { item -> parseTrack(item)?.let(out::add) }
        return out
    }

    fun track(id: Long): Track = parseTrack(json("$API/tracks/$id")) ?: throw ApiException("Bad track JSON")

    // ---------------------------------------------------------------- streaming

    /**
     * Превращает URL транскодинга в прямой URL (mp3 или m3u8). Если track_authorization
     * устарел (404/403 — частое дело для давно загруженных списков), берём свежие данные трека.
     */
    fun resolveStream(trackId: Long, transcodingUrl: String?, trackAuth: String?): String {
        if (transcodingUrl != null) {
            try {
                return resolveTranscoding(transcodingUrl, trackAuth)
            } catch (e: ApiException) {
                if (e.code !in setOf(401, 403, 404)) throw e
                Log.i(TAG, "stale transcoding for $trackId (${e.code}), refetching track")
            }
        }
        val fresh = track(trackId)
        return resolveTranscoding(fresh.transcodingUrl ?: throw ApiException("No playable transcodings"), fresh.trackAuthorization)
    }

    private fun resolveTranscoding(transcodingUrl: String, trackAuth: String?): String {
        val u = transcodingUrl.toHttpUrl().newBuilder()
        if (trackAuth != null && transcodingUrl.toHttpUrl().queryParameter("track_authorization") == null) {
            u.addQueryParameter("track_authorization", trackAuth)
        }
        return call(u.build().toString()) { r ->
            JSONObject(r.body!!.string()).optStringOrNull("url") ?: throw ApiException("No stream URL in response")
        }
    }

    // ---------------------------------------------------------------- likes

    /** Требует входа. Отправляется с cookie WebView (DataDome) и её User-Agent — как в десктопе. */
    fun setLiked(userId: String, trackId: Long, liked: Boolean) {
        if (token == null) throw ApiException("Not signed in", 401)
        call(
            "$API/users/$userId/track_likes/$trackId",
            method = if (liked) "PUT" else "DELETE",
            withCookies = true,
        ) { }
    }

    // ---------------------------------------------------------------- parsing

    /** Порт parse_track_value: выбираем лучший транскодинг по тем же правилам, что и десктоп. */
    fun parseTrack(o: JSONObject): Track? {
        if (!o.has("id") || !o.has("title")) return null
        val policy = o.optStringOrNull("policy")
        val durationMs = o.optLong("duration")
        var best: Triple<Int, String, Boolean>? = null
        var bestIsHls = false
        o.optJSONObject("media")?.optJSONArray("transcodings")?.forEachObject { t ->
            val url = t.optStringOrNull("url") ?: return@forEachObject
            val snipped = t.optBoolean("snipped", false)
            val format = t.optJSONObject("format")
            val protocol = format?.optString("protocol").orEmpty()
            val mime = format?.optString("mime_type").orEmpty()
            val preset = t.optString("preset")
            if (preset == "abr_sq" || mime == "audio/mpegurl" || url.endsWith("/abr_sq/stream/hls")) return@forEachObject
            // Протоколы ctr-encrypted-hls / cbc-encrypted-hls (DRM) пропускаются, как и на десктопе.
            var score = when (protocol) {
                "progressive" -> 1000
                "hls" -> 500
                else -> return@forEachObject
            }
            if (!snipped && !url.contains("/preview/")) score += 200
            score += when {
                preset == "aac_160k" || mime.contains("mp4a.40.2") -> 50
                preset == "mp3_1_0" -> 40
                preset == "aac_96k" -> 30
                else -> 0
            }
            if (best == null || score > best!!.first) {
                best = Triple(score, url, snipped || url.contains("/preview/"))
                bestIsHls = protocol == "hls"
            }
        }
        val user = o.optJSONObject("user")
        return Track(
            id = o.getLong("id"),
            title = o.optString("title", "Unknown Title"),
            artist = user?.optString("username") ?: "Unknown Artist",
            durationMs = durationMs,
            fullDurationMs = if (o.has("full_duration")) o.optLong("full_duration") else null,
            policy = policy,
            isSnipped = (best?.third ?: false) || policy == "SNIP" || durationMs == 30_000L,
            transcodingUrl = best?.second,
            isHls = bestIsHls,
            artworkUrl = o.optStringOrNull("artwork_url") ?: user?.optStringOrNull("avatar_url"),
            permalinkUrl = o.optStringOrNull("permalink_url"),
            trackAuthorization = o.optStringOrNull("track_authorization"),
        )
    }

    private fun parsePlaylist(o: JSONObject): Playlist? {
        if (!o.has("id")) return null
        return Playlist(
            id = o.getLong("id"),
            title = o.optString("title", "Untitled Playlist"),
            author = o.optJSONObject("user")?.optString("username") ?: "Unknown",
            trackCount = o.optInt("track_count"),
            artworkUrl = o.optStringOrNull("artwork_url")
                ?: o.optJSONArray("tracks")?.optJSONObject(0)?.optStringOrNull("artwork_url"),
            permalinkUrl = o.optStringOrNull("permalink_url"),
        )
    }
}

internal fun JSONObject.optStringOrNull(key: String): String? =
    if (isNull(key)) null else optString(key).takeIf { it.isNotEmpty() }

internal inline fun JSONArray.forEachObject(block: (JSONObject) -> Unit) {
    for (i in 0 until length()) optJSONObject(i)?.let(block)
}
