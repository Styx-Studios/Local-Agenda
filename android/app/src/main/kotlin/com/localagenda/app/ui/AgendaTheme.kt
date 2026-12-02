package com.localagenda.app.ui

import android.graphics.Color as AndroidColor
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

private val Light = lightColorScheme(
    primary = Color(0xFF4F46E5),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE2E1FF),
    onPrimaryContainer = Color(0xFF1E1A6B),
    background = Color(0xFFFBF8FF),
    surface = Color(0xFFFBF8FF),
    surfaceVariant = Color(0xFFE4E1EC),
    surfaceContainer = Color(0xFFEFECF4),
    surfaceContainerLow = Color(0xFFF5F2FA),
    outlineVariant = Color(0xFFC7C5D0),
)
private val Dark = darkColorScheme(
    primary = Color(0xFFC2C1FF),
    onPrimary = Color(0xFF2A2778),
    primaryContainer = Color(0xFF3F3D91),
    onPrimaryContainer = Color(0xFFE2E1FF),
    background = Color(0xFF131318),
    surface = Color(0xFF131318),
    surfaceVariant = Color(0xFF46464F),
    surfaceContainer = Color(0xFF1F1F25),
    surfaceContainerLow = Color(0xFF1B1B21),
    outlineVariant = Color(0xFF46464F),
)

/** The suite look: its own indigo, no dynamic colors. [mode] is `system`, `light` or `dark`. */
@Composable
fun AgendaTheme(mode: String, content: @Composable () -> Unit) {
    val dark = when (mode) {
        "light" -> false
        "dark" -> true
        else -> isSystemInDarkTheme()
    }
    // The system bars follow the app's own choice, not only the system's.
    val activity = LocalContext.current as? ComponentActivity
    LaunchedEffect(dark) {
        val style = if (dark) SystemBarStyle.dark(AndroidColor.TRANSPARENT) else SystemBarStyle.light(AndroidColor.TRANSPARENT, AndroidColor.TRANSPARENT)
        activity?.enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
    }
    MaterialTheme(colorScheme = if (dark) Dark else Light, content = content)
}

/** `#RRGGBB` to a color; [fallback] when the text is missing or not a color. */
fun parseColor(hex: String?, fallback: Color = Color(0xFF6366F1)): Color =
    runCatching { Color(AndroidColor.parseColor(hex ?: return fallback)) }.getOrDefault(fallback)

/** The colors offered for a calendar. */
val CalendarColors = listOf("#4F46E5", "#0B8F6B", "#D97706", "#DC2626", "#9333EA", "#0891B2", "#DB2777", "#65A30D")
