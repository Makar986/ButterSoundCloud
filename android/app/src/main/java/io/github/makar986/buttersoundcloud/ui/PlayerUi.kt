package io.github.makar986.buttersoundcloud.ui

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.OpenInNew
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.FavoriteBorder
import androidx.compose.material.icons.filled.FileOpen
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Repeat
import androidx.compose.material.icons.filled.RepeatOne
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.filled.SkipNext
import androidx.compose.material.icons.filled.SkipPrevious
import androidx.compose.material.icons.filled.SwapHoriz
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.media3.common.Player
import io.github.makar986.buttersoundcloud.R

// ====================================================================== мини-плеер

@Composable
fun MiniPlayer(vm: AppViewModel) {
    val p = vm.player
    if (p.mediaId == null) return
    Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh, modifier = Modifier.fillMaxWidth().clickable { vm.playerExpanded = true }) {
        Column {
            LinearProgressIndicator(
                progress = { if (p.durationMs > 0) (p.positionMs.toFloat() / p.durationMs).coerceIn(0f, 1f) else 0f },
                modifier = Modifier.fillMaxWidth().height(2.dp),
                drawStopIndicator = {},
                gapSize = 0.dp,
            )
            Row(Modifier.padding(horizontal = 12.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Artwork(p.artworkUri, 44.dp)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(p.title, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.SemiBold)
                    Text(p.artist, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                PlayPauseButton(p, small = true) { vm.togglePlay() }
                IconButton(onClick = { vm.next() }) { Icon(Icons.Default.SkipNext, null) }
            }
        }
    }
}

@Composable
private fun PlayPauseButton(p: PlayerUi, small: Boolean, onClick: () -> Unit) {
    val size = if (small) 40.dp else 72.dp
    Box(contentAlignment = Alignment.Center) {
        if (small) {
            IconButton(onClick = onClick, modifier = Modifier.size(size)) {
                Icon(if (p.isPlaying) Icons.Default.Pause else Icons.Default.PlayArrow, null)
            }
        } else {
            FilledIconButton(onClick = onClick, modifier = Modifier.size(size), shape = CircleShape) {
                Icon(if (p.isPlaying) Icons.Default.Pause else Icons.Default.PlayArrow, null, Modifier.size(40.dp))
            }
        }
        if (p.isBuffering) CircularProgressIndicator(Modifier.size(size), strokeWidth = 2.dp)
    }
}

// ====================================================================== полноэкранный плеер

@Composable
fun FullPlayer(vm: AppViewModel) {
    BackHandler { vm.playerExpanded = false }
    var page by rememberSaveable { mutableIntStateOf(0) }
    LaunchedEffect(page) {
        vm.lyricsVisible = page == 1
        if (page == 1 && vm.lyrics == LyricsUi.Idle) vm.loadLyrics()
    }

    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize().systemBarsPadding()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { vm.playerExpanded = false }) { Icon(Icons.Default.KeyboardArrowDown, stringResource(R.string.back)) }
                TabRow(selectedTabIndex = page, modifier = Modifier.weight(1f), containerColor = Color.Transparent) {
                    listOf(R.string.now_playing, R.string.lyrics, R.string.queue).forEachIndexed { i, label ->
                        Tab(selected = page == i, onClick = { page = i }, text = { Text(stringResource(label), maxLines = 1) })
                    }
                }
            }
            Box(Modifier.weight(1f)) {
                when (page) {
                    0 -> NowPlaying(vm)
                    1 -> LyricsPanel(vm)
                    else -> QueuePanel(vm)
                }
            }
            Controls(vm)
        }
    }
}

@Composable
private fun NowPlaying(vm: AppViewModel) {
    val p = vm.player
    val ctx = LocalContext.current
    val track = vm.currentTrack()
    Column(
        Modifier.fillMaxSize().padding(horizontal = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Artwork(p.artworkUri, 320.dp, Modifier.fillMaxWidth(0.9f).aspectRatio(1f), corner = 12.dp)
        Spacer(Modifier.height(24.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(p.title, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(p.artist, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                if (p.isPreview) { Spacer(Modifier.height(4.dp)); PreviewBadge() }
            }
            p.permalink?.let { url -> IconButton(onClick = { openUrl(ctx, url) }) { Icon(Icons.AutoMirrored.Filled.OpenInNew, stringResource(R.string.menu_open_sc)) } }
            if (vm.isLoggedIn && track != null) {
                val liked = vm.likedIds[track.id] == true
                IconButton(onClick = { vm.toggleLike(track) }) {
                    Icon(
                        if (liked) Icons.Default.Favorite else Icons.Default.FavoriteBorder, null,
                        tint = if (liked) MaterialTheme.colorScheme.secondary else MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }
    }
}

@Composable
private fun Controls(vm: AppViewModel) {
    val p = vm.player
    var dragging by remember { mutableStateOf(false) }
    var dragValue by remember { mutableFloatStateOf(0f) }
    val dur = p.durationMs.coerceAtLeast(1)
    Column(Modifier.padding(horizontal = 24.dp, vertical = 12.dp)) {
        Slider(
            value = if (dragging) dragValue else (p.positionMs.toFloat() / dur).coerceIn(0f, 1f),
            onValueChange = { dragging = true; dragValue = it },
            onValueChangeFinished = { vm.seekTo((dragValue * dur).toLong()); dragging = false },
        )
        Row {
            Text(formatTime(if (dragging) (dragValue * dur).toLong() else p.positionMs), style = MaterialTheme.typography.labelSmall)
            Spacer(Modifier.weight(1f))
            Text(formatTime(p.durationMs), style = MaterialTheme.typography.labelSmall)
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
            val shuffleTint by animateColorAsState(if (p.shuffle) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant, label = "shuffle")
            IconButton(onClick = { vm.toggleShuffle() }) { Icon(Icons.Default.Shuffle, null, tint = shuffleTint) }
            IconButton(onClick = { vm.previous() }, Modifier.size(56.dp)) { Icon(Icons.Default.SkipPrevious, null, Modifier.size(36.dp)) }
            PlayPauseButton(p, small = false) { vm.togglePlay() }
            IconButton(onClick = { vm.next() }, Modifier.size(56.dp)) { Icon(Icons.Default.SkipNext, null, Modifier.size(36.dp)) }
            IconButton(onClick = { vm.cycleRepeat() }) {
                Icon(
                    if (p.repeatMode == Player.REPEAT_MODE_ONE) Icons.Default.RepeatOne else Icons.Default.Repeat, null,
                    tint = if (p.repeatMode == Player.REPEAT_MODE_OFF) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.primary,
                )
            }
        }
    }
}

// ====================================================================== тексты

@Composable
private fun LyricsPanel(vm: AppViewModel) {
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(vm::importLyrics) }
    var searching by remember { mutableStateOf(false) }
    var q by remember(vm.player.mediaId) { mutableStateOf(vm.player.title) }

    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            val l = vm.lyrics
            val variantLabel = (l as? LyricsUi.Loaded)?.takeIf { it.variants.size > 1 }
                ?.let { "  ·  " + stringResource(R.string.lyrics_variant, it.index + 1, it.variants.size) }.orEmpty()
            Text(
                if (l is LyricsUi.Loaded) "${l.current.artist} — ${l.current.title}$variantLabel" else "",
                style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 8.dp),
            )
            IconButton(onClick = vm::nextLyricsVariant, enabled = l is LyricsUi.Loaded) { Icon(Icons.Default.SwapHoriz, stringResource(R.string.lyrics_next_variant)) }
            IconButton(onClick = { searching = !searching }) { Icon(if (searching) Icons.Default.Close else Icons.Default.Search, stringResource(R.string.lyrics_search)) }
            IconButton(onClick = { picker.launch(arrayOf("text/*", "application/octet-stream")) }) { Icon(Icons.Default.FileOpen, stringResource(R.string.lyrics_import)) }
        }
        if (searching) {
            Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(q, { q = it }, Modifier.weight(1f), singleLine = true)
                TextButton(onClick = { searching = false; vm.searchLyrics(q) }) { Text(stringResource(R.string.lyrics_search)) }
            }
        }
        when (val l = vm.lyrics) {
            LyricsUi.Idle, LyricsUi.Loading -> CenterMessage(stringResource(R.string.lyrics_loading))
            LyricsUi.NotFound -> CenterMessage(stringResource(R.string.lyrics_not_found))
            is LyricsUi.Loaded -> LyricsLines(vm, l)
        }
    }
}

@Composable
private fun LyricsLines(vm: AppViewModel, l: LyricsUi.Loaded) {
    val v = l.current
    val pos = vm.player.positionMs / 1000f
    val active = if (v.isSynced) v.lines.indexOfLast { it.timeSec <= pos + 0.25f } else -1
    val state = rememberLazyListState()
    LaunchedEffect(active, v) {
        if (active >= 0) state.animateScrollToItem((active - 3).coerceAtLeast(0))
    }
    LazyColumn(state = state, contentPadding = PaddingValues(horizontal = 24.dp, vertical = 16.dp), modifier = Modifier.fillMaxSize()) {
        if (!v.isSynced) item {
            Text(stringResource(R.string.lyrics_unsynced), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.secondary)
            Spacer(Modifier.height(8.dp))
        }
        itemsIndexed(v.lines) { i, line ->
            val isActive = i == active
            val color by animateColorAsState(
                when {
                    !v.isSynced -> MaterialTheme.colorScheme.onSurface
                    isActive -> MaterialTheme.colorScheme.primary
                    i < active -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f)
                    else -> MaterialTheme.colorScheme.onSurfaceVariant
                }, label = "lyric",
            )
            Text(
                line.text.ifBlank { "♪" },
                style = if (v.isSynced) MaterialTheme.typography.titleLarge else MaterialTheme.typography.bodyLarge,
                fontWeight = if (isActive) FontWeight.Bold else FontWeight.Normal,
                color = color,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(enabled = v.isSynced) { vm.seekTo((line.timeSec * 1000).toLong()) }
                    .padding(vertical = if (v.isSynced) 6.dp else 2.dp),
            )
        }
    }
}

// ====================================================================== очередь

@Composable
private fun QueuePanel(vm: AppViewModel) {
    val p = vm.player
    val state = rememberLazyListState()
    LaunchedEffect(Unit) { if (p.currentIndex > 2) state.scrollToItem(p.currentIndex - 2) }
    LazyColumn(state = state, modifier = Modifier.fillMaxSize()) {
        items(p.queue, key = { it.index }) { e ->
            val cur = e.index == p.currentIndex
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(if (cur) MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.35f) else Color.Transparent)
                    .clickable { vm.jumpToQueue(e.index) }
                    .padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("${e.index + 1}", Modifier.width(36.dp), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Start)
                Column(Modifier.weight(1f)) {
                    Text(e.title, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (cur) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface)
                    Text(e.artist, maxLines = 1, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (!cur) IconButton(onClick = { vm.removeFromQueue(e.index) }) { Icon(Icons.Default.Close, null, Modifier.size(18.dp)) }
            }
        }
    }
}
