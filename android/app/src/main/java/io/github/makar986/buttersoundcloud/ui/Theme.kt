package io.github.makar986.buttersoundcloud.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val Butter = Color(0xFFF6C945)
val SoundCloudOrange = Color(0xFFFF7A1A)

private val scheme = darkColorScheme(
    primary = Butter,
    onPrimary = Color(0xFF231A00),
    primaryContainer = Color(0xFF4A3B00),
    onPrimaryContainer = Color(0xFFFFE08A),
    secondary = SoundCloudOrange,
    secondaryContainer = Color(0xFF4A3B00),
    onSecondaryContainer = Color(0xFFFFE08A),
    onSecondary = Color.Black,
    background = Color(0xFF121212),
    onBackground = Color(0xFFEDEDED),
    surface = Color(0xFF121212),
    onSurface = Color(0xFFEDEDED),
    surfaceVariant = Color(0xFF242424),
    onSurfaceVariant = Color(0xFFB5B5B5),
    surfaceContainer = Color(0xFF1C1C1C),
    surfaceContainerHigh = Color(0xFF242424),
    surfaceContainerHighest = Color(0xFF2C2C2C),
    surfaceContainerLow = Color(0xFF181818),
    outline = Color(0xFF555555),
)

@Composable
fun ButterTheme(content: @Composable () -> Unit) = MaterialTheme(colorScheme = scheme, content = content)
