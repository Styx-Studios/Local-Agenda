package com.localagenda.app.ui

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import androidx.compose.foundation.clickable
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.padding
import com.localagenda.app.R
import com.localagenda.app.widget.NextWidgetReceiver

/** Settings: ask the launcher to put the "Next" widget on the home screen (when it supports pinning). */
@Composable
fun WidgetSection() {
    val context = LocalContext.current
    val manager = AppWidgetManager.getInstance(context)
    if (!manager.isRequestPinAppWidgetSupported) return
    Text(stringResource(R.string.widget_section), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(start = 16.dp, top = 20.dp, bottom = 4.dp))
    ListItem(
        modifier = Modifier.clickable { manager.requestPinAppWidget(ComponentName(context, NextWidgetReceiver::class.java), null, null) },
        headlineContent = { Text(stringResource(R.string.widget_add)) },
        supportingContent = { Text(stringResource(R.string.widget_description)) },
    )
}
