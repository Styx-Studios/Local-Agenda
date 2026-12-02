package com.localagenda.app.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.R

/** The brand gradient of the app icon (indigo, as in the other suite apps). */
val BrandGradient = Brush.verticalGradient(listOf(Color(0xFF6366F1), Color(0xFF4338CA)))

/** The top of the side panel: the app icon on its tile and the name. */
@Composable
fun DrawerHeader() {
    Row(Modifier.padding(start = 28.dp, end = 28.dp, top = 16.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(48.dp).clip(RoundedCornerShape(14.dp)).background(BrandGradient), contentAlignment = Alignment.Center) {
            // The launcher foreground is drawn for a 108dp canvas with a 66dp safe zone; crop it to the glyph.
            Image(painterResource(R.drawable.ic_launcher_foreground), null, Modifier.requiredSize(78.dp))
        }
        Spacer(Modifier.width(14.dp))
        Column {
            Text(stringResource(R.string.app_name), style = MaterialTheme.typography.titleLarge)
            Text(stringResource(R.string.drawer_tagline), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/** A calendar's color as a small rounded swatch. */
@Composable
fun Swatch(color: Color, modifier: Modifier = Modifier) {
    Box(modifier.size(16.dp).clip(RoundedCornerShape(5.dp)).background(color))
}

/** A quiet count at the end of a panel row. */
@Composable
fun CountBadge(count: Int) {
    if (count > 0) Text(count.toString(), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

/** A small section label in the panel. */
@Composable
fun DrawerSection(text: String) {
    Text(text, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(start = 28.dp, end = 28.dp, top = 12.dp, bottom = 6.dp))
}
