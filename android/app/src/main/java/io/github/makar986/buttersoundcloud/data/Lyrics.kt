package io.github.makar986.buttersoundcloud.data

import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** Порт src/lyrics.rs (LRCLIB + парсинг LRC). Whisper на Android не поддерживается. */
data class LyricLine(val timeSec: Float, val text: String)

data class LyricsVariant(
    val id: Long?,
    val title: String,
    val artist: String,
    val isSynced: Boolean,
    val lines: List<LyricLine>,
)

object Lyrics {
    private const val BASE = "https://lrclib.net/api"
    private const val UA = "ButterSoundCloud-Android/0.1.0 (https://github.com/Makar986/ButterSoundCloud)"

    private val junk = listOf(
        "official music video", "official video", "official audio", "official track", "music video",
        "lyric video", "lyrics video", "visualizer", "lyrics", "audio", "remastered", "hq", "hd",
    ).flatMap { listOf("($it)", "[$it]") }

    fun cleanTitle(s: String): String {
        var res = s.replace('–', '-').replace('—', '-')
        for (p in junk) {
            val i = res.lowercase().indexOf(p)
            if (i >= 0) res = res.removeRange(i, i + p.length)
        }
        return res.trim()
    }

    fun splitArtistTitle(s: String): Pair<String, String>? {
        val i = s.indexOf(" - ")
        if (i < 0) return null
        val a = s.substring(0, i).trim()
        val t = s.substring(i + 3).trim()
        return if (a.isNotEmpty() && t.isNotEmpty()) a to t else null
    }

    private val tsRe = Regex("""^\[(\d+):(\d+(?:\.\d+)?)]""")

    fun parseLrc(content: String): List<LyricLine> {
        val out = mutableListOf<LyricLine>()
        for (raw in content.lineSequence()) {
            var rest = raw.trim()
            if (rest.isEmpty()) continue
            val times = mutableListOf<Float>()
            while (true) {
                val m = tsRe.find(rest) ?: break
                times += m.groupValues[1].toFloat() * 60f + m.groupValues[2].toFloat()
                rest = rest.substring(m.range.last + 1).trimStart()
            }
            times.forEach { out += LyricLine(it, rest.trim()) }
        }
        return out.sortedBy { it.timeSec }
    }

    fun parsePlain(content: String) =
        content.lineSequence().map { it.trim() }.filter { it.isNotEmpty() }.map { LyricLine(0f, it) }.toList()

    fun parseImported(content: String, fileName: String): LyricsVariant? {
        val synced = parseLrc(content)
        if (synced.any { it.timeSec > 0f }) return LyricsVariant(null, fileName, "file", true, synced)
        val plain = parsePlain(content)
        return if (plain.isEmpty()) null else LyricsVariant(null, fileName, "file", false, plain)
    }

    private fun variantOf(o: JSONObject, fbTitle: String, fbArtist: String): LyricsVariant? {
        val id = if (o.has("id")) o.optLong("id") else null
        val title = o.optStringOrNull("trackName") ?: fbTitle
        val artist = o.optStringOrNull("artistName") ?: fbArtist
        o.optStringOrNull("syncedLyrics")?.let { parseLrc(it) }?.takeIf { it.isNotEmpty() }?.let {
            return LyricsVariant(id, title, artist, true, it)
        }
        if (o.optBoolean("instrumental")) return LyricsVariant(id, title, artist, false, listOf(LyricLine(0f, "🎶 Instrumental")))
        o.optStringOrNull("plainLyrics")?.let { parsePlain(it) }?.takeIf { it.isNotEmpty() }?.let {
            return LyricsVariant(id, title, artist, false, it)
        }
        return null
    }

    private fun get(proxy: String?, url: String): String? {
        val req = Request.Builder().url(url).header("User-Agent", UA).build()
        return runCatching {
            Http.client(proxy).newCall(req).execute().use { if (it.isSuccessful) it.body?.string() else null }
        }.getOrNull()
    }

    private fun addUnique(list: MutableList<LyricsVariant>, v: LyricsVariant) {
        val dup = list.any {
            (v.id != null && it.id == v.id) ||
                (it.lines.size == v.lines.size && it.title.equals(v.title, true) && it.artist.equals(v.artist, true))
        }
        if (!dup) list += v
    }

    /** Блокирующий. Возвращает варианты, синхронизированные — первыми. */
    fun fetch(rawTitle: String, rawArtist: String, durationSec: Int?, proxy: String?): List<LyricsVariant> {
        val cleaned = cleanTitle(rawTitle)
        val (artist, title) = splitArtistTitle(cleaned) ?: (rawArtist to cleaned)
        val variants = mutableListOf<LyricsVariant>()

        val getUrl = "$BASE/get".toHttpUrl().newBuilder()
            .addQueryParameter("artist_name", artist).addQueryParameter("track_name", title)
            .apply { if (durationSec != null && durationSec > 5) addQueryParameter("duration", durationSec.toString()) }
            .build().toString()
        get(proxy, getUrl)?.let { runCatching { variantOf(JSONObject(it), title, artist) }.getOrNull() }?.let(variants::add)

        val queries = listOf("$artist $title", if (artist != rawArtist) "$rawArtist $cleaned" else cleaned, title)
        for (q in queries.map { it.trim() }.filter { it.isNotEmpty() }.distinct()) {
            searchInto(variants, q, proxy, title, artist)
            if (variants.size >= 6) break
        }
        return variants.sortedByDescending { it.isSynced }
    }

    fun search(query: String, proxy: String?): List<LyricsVariant> {
        val out = mutableListOf<LyricsVariant>()
        searchInto(out, query.trim(), proxy, query, "")
        return out.sortedByDescending { it.isSynced }
    }

    private fun searchInto(out: MutableList<LyricsVariant>, q: String, proxy: String?, fbTitle: String, fbArtist: String) {
        val url = "$BASE/search".toHttpUrl().newBuilder().addQueryParameter("q", q).build().toString()
        val body = get(proxy, url) ?: return
        val arr = runCatching { JSONArray(body) }.getOrNull() ?: return
        arr.forEachObject { o -> variantOf(o, fbTitle, fbArtist)?.let { addUnique(out, it) } }
    }

    // ---- локальное сохранение выбранного варианта (аналог lyrics_cache на десктопе)

    private fun file(dir: File, trackId: Long) = File(File(dir, "lyrics"), "$trackId.json")

    fun save(dir: File, trackId: Long, v: LyricsVariant) {
        val f = file(dir, trackId)
        f.parentFile?.mkdirs()
        val lines = JSONArray()
        v.lines.forEach { lines.put(JSONObject().put("t", it.timeSec.toDouble()).put("x", it.text)) }
        val o = JSONObject().put("title", v.title).put("artist", v.artist).put("synced", v.isSynced).put("lines", lines)
        v.id?.let { o.put("id", it) }
        f.writeText(o.toString())
    }

    fun load(dir: File, trackId: Long): LyricsVariant? = runCatching {
        val o = JSONObject(file(dir, trackId).takeIf { it.exists() }?.readText() ?: return null)
        val lines = mutableListOf<LyricLine>()
        o.getJSONArray("lines").forEachObject { lines += LyricLine(it.getDouble("t").toFloat(), it.getString("x")) }
        LyricsVariant(if (o.has("id")) o.getLong("id") else null, o.getString("title"), o.getString("artist"), o.getBoolean("synced"), lines)
    }.getOrNull()
}
