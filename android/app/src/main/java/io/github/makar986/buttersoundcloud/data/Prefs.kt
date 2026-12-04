package io.github.makar986.buttersoundcloud.data

import android.content.Context
import androidx.core.content.edit

/**
 * Аналог AppConfig из десктопа. Хранится в приватном хранилище приложения
 * (недоступно другим приложениям без root), allowBackup=false.
 */
class Prefs(context: Context) {
    private val sp = context.getSharedPreferences("butter_soundcloud", Context.MODE_PRIVATE)

    var oauthToken: String
        get() = sp.getString("oauth_token", "") ?: ""
        set(v) = sp.edit { putString("oauth_token", v.trim()) }

    /** ID пользователя, чьи лайки/плейлисты показываем (свой после входа или публичный в гостевом режиме). */
    var userId: String
        get() = sp.getString("user_id", "") ?: ""
        set(v) = sp.edit { putString("user_id", v.trim()) }

    /** true — userId взят из /me (вход выполнен), false — публичный профиль. */
    var userIsMe: Boolean
        get() = sp.getBoolean("user_is_me", false)
        set(v) = sp.edit { putBoolean("user_is_me", v) }

    /** User-Agent WebView, в которой проходил вход: DataDome-cookie привязаны к UA. */
    var webUserAgent: String
        get() = sp.getString("web_ua", "") ?: ""
        set(v) = sp.edit { putString("web_ua", v) }

    var clientId: String
        get() = sp.getString("client_id", "") ?: ""
        set(v) = sp.edit { putString("client_id", v) }

    var proxyEnabled: Boolean
        get() = sp.getBoolean("proxy_enabled", false)
        set(v) = sp.edit { putBoolean("proxy_enabled", v) }

    var proxyUrl: String
        get() = sp.getString("proxy_url", "socks5h://127.0.0.1:1080") ?: ""
        set(v) = sp.edit { putString("proxy_url", v.trim()) }

    /** Player.REPEAT_MODE_* */
    var repeatMode: Int
        get() = sp.getInt("repeat_mode", 2)
        set(v) = sp.edit { putInt("repeat_mode", v) }

    var shuffle: Boolean
        get() = sp.getBoolean("shuffle", false)
        set(v) = sp.edit { putBoolean("shuffle", v) }

    fun activeProxy(): String? = proxyUrl.takeIf { proxyEnabled && it.isNotBlank() }

    fun clearAccount() = sp.edit {
        remove("oauth_token"); remove("user_id"); remove("user_is_me"); remove("web_ua")
    }
}
