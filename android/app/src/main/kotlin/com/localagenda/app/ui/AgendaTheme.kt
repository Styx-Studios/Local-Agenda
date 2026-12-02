package com.localagenda.app.ui

import android.graphics.Color as AndroidColor
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight

// Suite palette (same as Local Keys): indigo brand, tinted neutrals, no dynamic color so the app looks the same everywhere.
private val Light = lightColorScheme(
    primary = Color(0xFF4F46E5), onPrimary = Color.White,
    primaryContainer = Color(0xFFE2E1FF), onPrimaryContainer = Color(0xFF1E1A6B),
    secondary = Color(0xFF5C5D72), onSecondary = Color.White,
    secondaryContainer = Color(0xFFE1E0F9), onSecondaryContainer = Color(0xFF191A2C),
    tertiary = Color(0xFF7A5368), onTertiary = Color.White,
    tertiaryContainer = Color(0xFFFFD8EA), onTertiaryContainer = Color(0xFF2F1124),
    error = Color(0xFFBA1A1A), onError = Color.White,
    errorContainer = Color(0xFFFFDAD6), onErrorContainer = Color(0xFF410002),
    background = Color(0xFFFBF8FF), onBackground = Color(0xFF1B1B21),
    surface = Color(0xFFFBF8FF), onSurface = Color(0xFF1B1B21),
    surfaceVariant = Color(0xFFE4E1EC), onSurfaceVariant = Color(0xFF46464F),
    outline = Color(0xFF777680), outlineVariant = Color(0xFFC7C5D0),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color(0xFFF5F2FA),
    surfaceContainer = Color(0xFFEFECF4), surfaceContainerHigh = Color(0xFFE9E7EF),
    surfaceContainerHighest = Color(0xFFE4E1E9),
    inverseSurface = Color(0xFF303036), inverseOnSurface = Color(0xFFF2EFF7), inversePrimary = Color(0xFFC2C1FF),
)
private val Dark = darkColorScheme(
    primary = Color(0xFFC2C1FF), onPrimary = Color(0xFF2A2785),
    primaryContainer = Color(0xFF3F3B9E), onPrimaryContainer = Color(0xFFE2E1FF),
    secondary = Color(0xFFC5C4DD), onSecondary = Color(0xFF2E2F42),
    secondaryContainer = Color(0xFF444559), onSecondaryContainer = Color(0xFFE1E0F9),
    tertiary = Color(0xFFEAB9D2), onTertiary = Color(0xFF472639),
    tertiaryContainer = Color(0xFF603C50), onTertiaryContainer = Color(0xFFFFD8EA),
    error = Color(0xFFFFB4AB), onError = Color(0xFF690005),
    errorContainer = Color(0xFF93000A), onErrorContainer = Color(0xFFFFDAD6),
    background = Color(0xFF131318), onBackground = Color(0xFFE4E1E9),
    surface = Color(0xFF131318), onSurface = Color(0xFFE4E1E9),
    surfaceVariant = Color(0xFF46464F), onSurfaceVariant = Color(0xFFC7C5D0),
    outline = Color(0xFF918F9A), outlineVariant = Color(0xFF46464F),
    surfaceContainerLowest = Color(0xFF0E0E13), surfaceContainerLow = Color(0xFF1B1B21),
    surfaceContainer = Color(0xFF1F1F25), surfaceContainerHigh = Color(0xFF2A292F),
    surfaceContainerHighest = Color(0xFF34343A),
    inverseSurface = Color(0xFFE4E1E9), inverseOnSurface = Color(0xFF303036), inversePrimary = Color(0xFF4F46E5),
)

/** Slightly firmer titles than the Material default; body text stays as is. */
private val AgendaTypography = Typography().let {
    it.copy(
        titleLarge = it.titleLarge.copy(fontWeight = FontWeight.SemiBold),
        titleMedium = it.titleMedium.copy(fontWeight = FontWeight.SemiBold),
        titleSmall = it.titleSmall.copy(fontWeight = FontWeight.SemiBold),
        labelLarge = it.labelLarge.copy(fontWeight = FontWeight.Medium),
    )
}

/** Tint for weekend columns and other quiet banding, readable in both themes. */
@Composable
fun weekendTint(): Color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.045f)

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
    MaterialTheme(colorScheme = if (dark) Dark else Light, typography = AgendaTypography, content = content)
}

/** `#RRGGBB` to a color; [fallback] when the text is missing or not a color. */
fun parseColor(hex: String?, fallback: Color = Color(0xFF6366F1)): Color =
    runCatching { Color(AndroidColor.parseColor(hex ?: return fallback)) }.getOrDefault(fallback)

/** The colors offered for a calendar. */
val CalendarColors = com.localagenda.app.logic.CALENDAR_COLORS

/** Text color that reads on a calendar-colored fill (white on dark colors, near-black on light ones). */
fun onCalendarColor(fill: Color): Color = if (fill.luminance() > 0.55f) Color(0xFF1B1B21) else Color.White

/** Alpha for a calendar color used as a soft chip background: stronger on dark surfaces so it keeps its contrast. */
@Composable
fun chipTintAlpha(): Float = if (MaterialTheme.colorScheme.background.luminance() < 0.5f) 0.40f else 0.20f
