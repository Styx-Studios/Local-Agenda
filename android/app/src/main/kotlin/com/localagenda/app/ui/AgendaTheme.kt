package com.localagenda.app.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val Light = lightColorScheme(primary = Color(0xFF3F51B5), onPrimary = Color.White)
private val Dark = darkColorScheme(primary = Color(0xFF9FA8DA), onPrimary = Color(0xFF101116))

/** The suite look: its own indigo, no dynamic colors, light and dark by the system setting. */
@Composable
fun AgendaTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) Dark else Light, content = content)
}
