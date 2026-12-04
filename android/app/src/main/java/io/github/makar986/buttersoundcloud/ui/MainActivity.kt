package io.github.makar986.buttersoundcloud.ui

import android.Manifest
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Favorite
import androidx.compose.material.icons.filled.LibraryMusic
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import io.github.makar986.buttersoundcloud.R

class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent { ButterTheme { AppRoot(vm) } }
    }
}

@Composable
private fun AppRoot(vm: AppViewModel) {
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(Unit) { vm.messageFlow.collect { snackbar.showSnackbar(it) } }

    // Android 13+: без разрешения уведомление плеера (и управление с экрана блокировки) не показывается.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {}
        LaunchedEffect(Unit) { launcher.launch(Manifest.permission.POST_NOTIFICATIONS) }
    }

    Box(Modifier.fillMaxSize()) {
        Scaffold(
            snackbarHost = { SnackbarHost(snackbar) },
            bottomBar = {
                Column {
                    MiniPlayer(vm)
                    NavigationBar {
                        tabs.forEach { (tab, icon, label) ->
                            NavigationBarItem(
                                selected = vm.tab == tab,
                                onClick = {
                                    if (vm.tab == tab && tab == Tab.PLAYLISTS) vm.openPlaylist(null)
                                    vm.tab = tab
                                },
                                icon = { Icon(icon, null) },
                                label = { Text(stringResource(label), maxLines = 1) },
                            )
                        }
                    }
                }
            },
        ) { pad ->
            Box(Modifier.padding(pad).fillMaxSize()) {
                when (vm.tab) {
                    Tab.SEARCH -> SearchScreen(vm)
                    Tab.PLAYLISTS -> PlaylistsScreen(vm)
                    Tab.LIKES -> LikesScreen(vm)
                    Tab.PROFILE -> ProfileScreen(vm)
                    Tab.SETTINGS -> SettingsScreen(vm)
                }
            }
        }

        AnimatedVisibility(
            visible = vm.playerExpanded && vm.player.mediaId != null,
            enter = slideInVertically { it },
            exit = slideOutVertically { it },
        ) { FullPlayer(vm) }

        vm.loginMode?.let { mode ->
            LoginScreen(
                mode = mode,
                previousToken = vm.savedToken,
                onToken = { token, ua -> vm.completeLogin(token, ua) },
                onClose = { vm.loginMode = null },
            )
        }
    }
}

private val tabs = listOf(
    Triple(Tab.SEARCH, Icons.Default.Search, R.string.tab_search),
    Triple(Tab.PLAYLISTS, Icons.Default.LibraryMusic, R.string.tab_playlists),
    Triple(Tab.LIKES, Icons.Default.Favorite, R.string.tab_likes),
    Triple(Tab.PROFILE, Icons.Default.Person, R.string.tab_profile),
    Triple(Tab.SETTINGS, Icons.Default.Settings, R.string.tab_settings),
)
