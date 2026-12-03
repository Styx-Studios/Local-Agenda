package com.localagenda.app.ui

import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.os.LocaleListCompat
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.BuildConfig
import com.localagenda.app.R
import com.localagenda.app.Screen

/** The `.ics` another app handed over: choose the calendar that takes it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ImportScreen(vm: AgendaViewModel, screen: Screen.ImportInto) {
    val state by vm.state.collectAsState()
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.import_title)) },
                navigationIcon = { IconButton(onClick = vm::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back)) } },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            Text(stringResource(R.string.import_hint), Modifier.padding(16.dp), style = MaterialTheme.typography.bodyMedium)
            LazyColumn {
                items(state.calendars.filter { it.available }, key = { it.key }) { c ->
                    Row(Modifier.fillMaxWidth().clickable { vm.importInto(c.key, screen.text) }.padding(horizontal = 16.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                        ColorDot(parseColor(c.color), 14.dp)
                        Spacer(Modifier.width(16.dp))
                        Text(c.name, style = MaterialTheme.typography.bodyLarge)
                    }
                    HorizontalDivider()
                }
            }
        }
    }
}

/** Language and theme; the language is the system's per-app locale (Android 13+) or AppCompat's (before). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(vm: AgendaViewModel) {
    val state by vm.state.collectAsState()
    val tags = AppCompatDelegate.getApplicationLocales().toLanguageTags()
    val language = when {
        tags.isEmpty() -> ""
        tags.startsWith("pt") -> "pt-BR"
        tags.startsWith("es") -> "es"
        else -> "en"
    }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.settings)) },
                navigationIcon = { IconButton(onClick = vm::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, stringResource(R.string.back)) } },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())) {
            SectionTitle(stringResource(R.string.language))
            Choice(stringResource(R.string.follow_system), language == "") { AppCompatDelegate.setApplicationLocales(LocaleListCompat.getEmptyLocaleList()) }
            Choice(stringResource(R.string.lang_en), language == "en") { AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags("en")) }
            Choice(stringResource(R.string.lang_pt_br), language == "pt-BR") { AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags("pt-BR")) }
            Choice(stringResource(R.string.lang_es), language == "es") { AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags("es")) }
            SectionTitle(stringResource(R.string.theme))
            Choice(stringResource(R.string.follow_system), state.theme == "system") { vm.setTheme("system") }
            Choice(stringResource(R.string.theme_light), state.theme == "light") { vm.setTheme("light") }
            Choice(stringResource(R.string.theme_dark), state.theme == "dark") { vm.setTheme("dark") }
            SectionTitle(stringResource(R.string.health_title))
            ListItem(
                modifier = Modifier.clickable { vm.show(Screen.Health) },
                headlineContent = { Text(stringResource(R.string.health_open)) },
                supportingContent = { Text(stringResource(R.string.health_open_hint)) },
            )
            UpdatesSection(vm)
            WidgetSection()
            MirrorSection(vm)
            SectionTitle(stringResource(R.string.about))
            ListItem(headlineContent = { Text(stringResource(R.string.app_name)) }, supportingContent = { Text(stringResource(R.string.version, BuildConfig.VERSION_NAME)) })
        }
    }
}

@Composable
internal fun SectionTitle(text: String) {
    Text(text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(start = 16.dp, top = 20.dp, bottom = 4.dp))
}

@Composable
private fun Choice(label: String, selected: Boolean, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        RadioButton(selected, onClick = onClick, modifier = Modifier.size(40.dp))
        Spacer(Modifier.width(8.dp))
        Text(label)
    }
}
