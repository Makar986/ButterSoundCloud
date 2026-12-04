package io.github.makar986.buttersoundcloud.ui

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import io.github.makar986.buttersoundcloud.R
import kotlinx.coroutines.delay

/**
 * Компромисс авторизации на Android.
 *
 * Десктоп читает cookie SoundCloud прямо из профилей браузеров на диске. На Android
 * данные других приложений изолированы, поэтому вход идёт через встроенную WebView:
 * пользователь логинится на soundcloud.com, а мы забираем cookie `oauth_token`
 * (и DataDome-cookie для лайков) из CookieManager.
 *
 * Ограничения:
 *  - вход через Google в WebView запрещён самим Google (403 disallowed_useragent) —
 *    обходить это мы не пытаемся, вместо этого предлагаем пароль или ручной токен;
 *  - официальный OAuth требует зарегистрированного (модерируемого) приложения SoundCloud
 *    и выдаёт доступ к публичному api.soundcloud.com, а клиент, как и десктоп,
 *    работает с внутренним api-v2 веб-версии — поэтому используем web-сессию.
 */
@SuppressLint("SetJavaScriptEnabled")
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LoginScreen(
    mode: LoginMode,
    previousToken: String,
    onToken: (token: String, userAgent: String) -> Unit,
    onClose: () -> Unit,
) {
    var webView by remember { mutableStateOf<WebView?>(null) }
    var loading by remember { mutableStateOf(true) }
    var delivered by remember { mutableStateOf(false) }

    BackHandler {
        val wv = webView
        if (wv != null && wv.canGoBack()) wv.goBack() else onClose()
    }

    fun checkCookies() {
        if (delivered || mode != LoginMode.SIGN_IN) return
        val token = readCookie("oauth_token") ?: return
        if (token == previousToken) return
        delivered = true
        onToken(token, webView?.settings?.userAgentString.orEmpty())
        onClose()
    }

    // Cookie может появиться после XHR без перехода страницы — опрашиваем.
    LaunchedEffect(mode) {
        while (!delivered) {
            delay(1000)
            checkCookies()
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            CookieManager.getInstance().flush()
            webView?.destroy()
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(if (mode == LoginMode.SIGN_IN) R.string.login_title else R.string.refresh_session)) },
                navigationIcon = {
                    IconButton(onClick = onClose) { Icon(Icons.Default.Close, stringResource(R.string.cancel)) }
                },
                actions = {
                    if (mode == LoginMode.REFRESH) {
                        TextButton(onClick = {
                            // При обновлении сессии отдаём и токен (вдруг сменился), и UA.
                            readCookie("oauth_token")?.let { onToken(it, webView?.settings?.userAgentString.orEmpty()) }
                            onClose()
                        }) { Text(stringResource(R.string.done)) }
                    }
                },
            )
        },
    ) { pad ->
        Column(Modifier.padding(pad).fillMaxSize()) {
            if (mode == LoginMode.SIGN_IN) {
                Text(
                    stringResource(R.string.login_hint),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                )
            }
            if (loading) LinearProgressIndicator(Modifier.fillMaxWidth())
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    WebView(ctx).apply {
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        CookieManager.getInstance().setAcceptCookie(true)
                        // DataDome ставит cookie со своих доменов
                        CookieManager.getInstance().setAcceptThirdPartyCookies(this, true)
                        webViewClient = object : WebViewClient() {
                            override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) { loading = true }
                            override fun onPageFinished(view: WebView?, url: String?) {
                                loading = false
                                checkCookies()
                            }
                            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?) = false
                        }
                        loadUrl(if (mode == LoginMode.SIGN_IN) "https://soundcloud.com/signin" else "https://soundcloud.com/discover")
                        webView = this
                    }
                },
            )
        }
    }
}

private fun readCookie(name: String): String? {
    val raw = CookieManager.getInstance().getCookie("https://soundcloud.com") ?: return null
    return raw.split(';').map { it.trim() }
        .firstOrNull { it.startsWith("$name=") }
        ?.substringAfter('=')
        ?.takeIf { it.isNotBlank() }
}
