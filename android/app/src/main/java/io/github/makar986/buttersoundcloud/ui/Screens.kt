package io.github.makar986.buttersoundcloud.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Login
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.automirrored.filled.Sort
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.ContentPaste
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.makar986.buttersoundcloud.R
import io.github.makar986.buttersoundcloud.data.Playlist
import io.github.makar986.buttersoundcloud.data.Track

// ====================================================================== общий список треков

@Composable
private fun TrackList(
    tracks: List<Track>,
    vm: AppViewModel,
    header: (@Composable () -> Unit)? = null,
    showPlayButtons: Boolean = true,
) {
    val current = vm.player.mediaId
    val showLike = vm.isLoggedIn
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 8.dp)) {
        header?.let { item { it() } }
        if (showPlayButtons && tracks.isNotEmpty()) {
            item {
                Row(Modifier.padding(horizontal = 16.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(onClick = { vm.playTracks(tracks, 0) }) {
                        Icon(Icons.Default.PlayArrow, null); Spacer(Modifier.width(6.dp)); Text(stringResource(R.string.play_all))
                    }
                    FilledTonalButton(onClick = { vm.playTracks(tracks, 0, shuffle = true) }) {
                        Icon(Icons.Default.Shuffle, null); Spacer(Modifier.width(6.dp)); Text(stringResource(R.string.shuffle_play))
                    }
                }
            }
        }
        itemsIndexed(tracks, key = { i, t -> "${t.id}-$i" }) { i, t ->
            TrackRow(
                track = t,
                isCurrent = t.id.toString() == current,
                liked = if (showLike) vm.likedIds[t.id] == true else null,
                vm = vm,
                onClick = { vm.playTracks(tracks, i) },
            )
        }
    }
}

@Composable
private fun NeedAccount(vm: AppViewModel) = CenterMessage(
    stringResource(R.string.need_account),
    action = stringResource(R.string.go_to_settings) to { vm.tab = Tab.SETTINGS },
)

// ====================================================================== Поиск

@Composable
fun SearchScreen(vm: AppViewModel) {
    val focus = LocalFocusManager.current
    Column(Modifier.fillMaxSize()) {
        OutlinedTextField(
            value = vm.query,
            onValueChange = { vm.query = it },
            modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
            placeholder = { Text(stringResource(R.string.search_hint)) },
            leadingIcon = { Icon(Icons.Default.Search, null) },
            trailingIcon = {
                if (vm.query.isNotEmpty()) IconButton(onClick = { vm.query = "" }) { Icon(Icons.Default.Clear, null) }
            },
            singleLine = true,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { focus.clearFocus(); vm.runSearch() }),
        )
        val s = vm.search
        when {
            s.loading -> CenterLoading()
            s.error != null -> CenterMessage(stringResource(R.string.error_fmt, s.error), action = stringResource(R.string.retry) to vm::runSearch)
            s.data == null -> CenterMessage(stringResource(R.string.search_empty))
            s.data.isEmpty() -> CenterMessage(stringResource(R.string.nothing_found))
            else -> TrackList(s.data, vm, showPlayButtons = false)
        }
    }
}

// ====================================================================== Лайки

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LikesScreen(vm: AppViewModel) {
    if (!vm.hasUser) return NeedAccount(vm)
    val l = vm.likes
    LaunchedEffect(Unit) { if (l.data == null && !l.loading) vm.reloadLikes() }
    PullToRefreshBox(isRefreshing = l.loading && l.data != null, onRefresh = vm::reloadLikes, modifier = Modifier.fillMaxSize()) {
        when {
            l.data == null && l.loading -> CenterLoading()
            l.data == null && l.error != null -> CenterMessage(stringResource(R.string.error_fmt, l.error), action = stringResource(R.string.retry) to vm::reloadLikes)
            l.data.isNullOrEmpty() -> CenterMessage(stringResource(R.string.likes_empty))
            else -> TrackList(vm.visibleLikes(), vm, header = { LikesToolbar(vm) })
        }
    }
}

@Composable
private fun LikesToolbar(vm: AppViewModel) {
    var sortMenu by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        OutlinedTextField(
            value = vm.likesFilter, onValueChange = { vm.likesFilter = it },
            modifier = Modifier.weight(1f),
            placeholder = { Text(stringResource(R.string.filter_hint)) },
            singleLine = true,
            trailingIcon = {
                if (vm.likesFilter.isNotEmpty()) IconButton(onClick = { vm.likesFilter = "" }) { Icon(Icons.Default.Clear, null) }
            },
        )
        Box {
            IconButton(onClick = { sortMenu = true }) { Icon(Icons.AutoMirrored.Filled.Sort, stringResource(R.string.sort)) }
            DropdownMenu(sortMenu, onDismissRequest = { sortMenu = false }) {
                listOf(
                    SortMode.DEFAULT to R.string.sort_default, SortMode.TITLE to R.string.sort_title,
                    SortMode.ARTIST to R.string.sort_artist, SortMode.DURATION to R.string.sort_duration,
                ).forEach { (mode, label) ->
                    DropdownMenuItem(
                        text = {
                            Text(stringResource(label), fontWeight = if (vm.likesSort == mode) FontWeight.Bold else FontWeight.Normal,
                                color = if (vm.likesSort == mode) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                        },
                        onClick = { vm.likesSort = mode; sortMenu = false },
                    )
                }
            }
        }
    }
}

// ====================================================================== Плейлисты

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlaylistsScreen(vm: AppViewModel) {
    if (!vm.hasUser) return NeedAccount(vm)
    vm.openPlaylist?.let { return PlaylistDetail(it, vm) }
    val p = vm.playlists
    LaunchedEffect(Unit) { if (p.data == null && !p.loading) vm.reloadPlaylists() }
    PullToRefreshBox(isRefreshing = p.loading && p.data != null, onRefresh = vm::reloadPlaylists, modifier = Modifier.fillMaxSize()) {
        when {
            p.data == null && p.loading -> CenterLoading()
            p.data == null && p.error != null -> CenterMessage(stringResource(R.string.error_fmt, p.error), action = stringResource(R.string.retry) to vm::reloadPlaylists)
            p.data.isNullOrEmpty() -> CenterMessage(stringResource(R.string.playlists_empty))
            else -> LazyColumn(Modifier.fillMaxSize()) {
                items(p.data, key = { it.id }) { pl -> PlaylistRow(pl) { vm.openPlaylist(pl) } }
            }
        }
    }
}

@Composable
private fun PlaylistRow(p: Playlist, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Artwork(p.artworkUrl?.replace("-large.", "-t300x300."), 64.dp)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(p.title, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyLarge)
            Text(
                "${p.author} · ${stringResource(R.string.tracks_count, p.trackCount)}",
                maxLines = 1, overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun PlaylistDetail(p: Playlist, vm: AppViewModel) {
    BackHandler { vm.openPlaylist(null) }
    val t = vm.playlistTracks
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(end = 16.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = { vm.openPlaylist(null) }) { Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back)) }
            Artwork(p.artworkUrl?.replace("-large.", "-t300x300."), 56.dp)
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text(p.title, maxLines = 2, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleMedium)
                Text(p.author, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        when {
            t.loading -> CenterLoading()
            t.error != null -> CenterMessage(stringResource(R.string.error_fmt, t.error), action = stringResource(R.string.retry) to { vm.openPlaylist(p) })
            t.data.isNullOrEmpty() -> CenterMessage(stringResource(R.string.nothing_found))
            else -> TrackList(t.data, vm)
        }
    }
}

// ====================================================================== Профиль

@Composable
fun ProfileScreen(vm: AppViewModel) {
    if (!vm.hasUser) return NeedAccount(vm)
    val p = vm.profile ?: return CenterLoading()
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Artwork(p.avatarUrl?.replace("-large.", "-t500x500."), 128.dp, corner = 64.dp)
        Spacer(Modifier.height(16.dp))
        Text(p.username, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
        p.fullName?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        if (!vm.isLoggedIn) {
            Spacer(Modifier.height(4.dp))
            Text(stringResource(R.string.profile_public), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.secondary)
        }
        Spacer(Modifier.height(16.dp))
        Text(stringResource(R.string.profile_likes, p.likesCount))
        Text(stringResource(R.string.profile_playlists, p.playlistLikesCount))
        Spacer(Modifier.height(24.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilledTonalButton(onClick = { vm.tab = Tab.LIKES }) { Text(stringResource(R.string.tab_likes)) }
            FilledTonalButton(onClick = { vm.tab = Tab.PLAYLISTS }) { Text(stringResource(R.string.tab_playlists)) }
        }
    }
}

// ====================================================================== Настройки

@Composable
fun SettingsScreen(vm: AppViewModel) {
    val ctx = LocalContext.current
    var tokenDialog by remember { mutableStateOf(false) }
    var guest by rememberSaveable { mutableStateOf("") }
    var proxyUrl by rememberSaveable { mutableStateOf(vm.proxyUrl) }
    LaunchedEffect(Unit) { vm.refreshCacheSize() }

    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Section(stringResource(R.string.account)) {
            val name = vm.profile?.username
            Text(
                when {
                    vm.isLoggedIn -> stringResource(R.string.logged_in_as, name ?: "…")
                    else -> stringResource(R.string.not_logged_in)
                },
                fontWeight = FontWeight.SemiBold,
            )
            if (vm.isLoggedIn) {
                OutlinedButton(onClick = { vm.loginMode = LoginMode.REFRESH }, modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Default.Refresh, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.refresh_session))
                }
                Hint(stringResource(R.string.refresh_session_hint))
                OutlinedButton(onClick = vm::logout, modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.AutoMirrored.Filled.Logout, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.logout))
                }
            } else {
                Button(onClick = { vm.loginMode = LoginMode.SIGN_IN }, modifier = Modifier.fillMaxWidth(), enabled = !vm.accountBusy) {
                    Icon(Icons.AutoMirrored.Filled.Login, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.login_webview))
                }
                Hint(stringResource(R.string.login_hint))
                OutlinedButton(onClick = { tokenDialog = true }, modifier = Modifier.fillMaxWidth(), enabled = !vm.accountBusy) {
                    Icon(Icons.Default.ContentPaste, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.paste_token))
                }
            }
        }

        if (!vm.isLoggedIn) {
            Section(stringResource(R.string.guest_title)) {
                Hint(stringResource(R.string.guest_hint))
                OutlinedTextField(
                    guest, { guest = it }, Modifier.fillMaxWidth(),
                    placeholder = { Text(stringResource(R.string.guest_field)) }, singleLine = true,
                )
                Button(onClick = { vm.setPublicProfile(guest) }, enabled = guest.isNotBlank() && !vm.accountBusy) {
                    Text(stringResource(R.string.apply))
                }
                if (vm.hasUser) {
                    TextButton(onClick = vm::logout) { Text(stringResource(R.string.logout)) }
                }
            }
        }

        Section(stringResource(R.string.proxy_title)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(stringResource(R.string.proxy_enable), Modifier.weight(1f))
                Switch(vm.proxyEnabled, { vm.setProxy(it, proxyUrl) })
            }
            OutlinedTextField(
                proxyUrl, { proxyUrl = it; vm.setProxy(vm.proxyEnabled, it) }, Modifier.fillMaxWidth(),
                singleLine = true, label = { Text("URL") },
            )
            Hint(stringResource(R.string.proxy_hint))
        }

        Section(stringResource(R.string.cache_title)) {
            Text(stringResource(R.string.cache_size, vm.cacheSizeMb))
            OutlinedButton(onClick = vm::clearCache) { Text(stringResource(R.string.cache_clear)) }
        }

        Section(stringResource(R.string.about_title)) {
            Text(stringResource(R.string.about_text))
            TextButton(onClick = { openUrl(ctx, "https://github.com/Makar986/ButterSoundCloud") }) { Text(stringResource(R.string.open_github)) }
        }
    }

    if (tokenDialog) {
        var token by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { tokenDialog = false },
            title = { Text(stringResource(R.string.paste_token)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Hint(stringResource(R.string.token_hint))
                    OutlinedTextField(token, { token = it.trim() }, singleLine = true, placeholder = { Text(stringResource(R.string.token_field)) })
                }
            },
            confirmButton = {
                TextButton(enabled = token.isNotBlank(), onClick = { tokenDialog = false; vm.completeLogin(token, null) }) {
                    Text(stringResource(R.string.save))
                }
            },
            dismissButton = { TextButton(onClick = { tokenDialog = false }) { Text(stringResource(R.string.cancel)) } },
        )
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainer)) {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Text(title, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.primary)
            HorizontalDivider()
            content()
        }
    }
}

@Composable
private fun Hint(text: String) =
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
