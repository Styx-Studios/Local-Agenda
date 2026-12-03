package com.localagenda.app.ui

import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import com.localagenda.app.logic.leavesToDrawer
import com.localagenda.app.logic.swipeStep
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.size
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PermanentDrawerSheet
import androidx.compose.material3.PermanentNavigationDrawer
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.CalendarEntry
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.Screen
import com.localagenda.app.Tab
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.logic.ViewMode
import com.localagenda.app.logic.rangeFor
import kotlinx.coroutines.launch

/** The things only the activity can start: the folder picker (and the share sheet). */
class Pickers(
    /** Ask for the notification permission (Android 13+). */
    val askNotifications: () -> Unit,
    val addFolder: () -> Unit,
    /** Create a calendar named so, colored so, inside a folder the user picks next. */
    val newCalendar: (name: String, color: String) -> Unit,
    /** Subscribe to [url] in a new folder inside a folder the user picks next. */
    val newSubscription: (url: String, name: String, color: String, minutes: UInt) -> Unit = { _, _, _, _ -> },
    val repick: (calendarKey: String) -> Unit,
)

private sealed interface MainDialog {
    data object AddChoice : MainDialog
    data object NewCalendar : MainDialog
    data object Subscribe : MainDialog
    data class Edit(val entry: CalendarEntry) : MainDialog
    data class Remove(val entry: CalendarEntry) : MainDialog
}

private const val PERMANENT_DRAWER_DP = 840

/** The main screen: the side panel with the calendars, the views and the Calendar/Tasks tabs. */
@Composable
fun MainScreen(vm: AgendaViewModel, pickers: Pickers, snackbar: SnackbarHostState) {
    val s by vm.state.collectAsState()
    var dialog by remember { mutableStateOf<MainDialog?>(null) }
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val permanent = LocalConfiguration.current.screenWidthDp >= PERMANENT_DRAWER_DP

    val actions = DrawerActions(
        onSelect = { key ->
            vm.select(key)
            scope.launch { drawer.close() }
        },
        onAdd = {
            scope.launch { drawer.close() }
            dialog = MainDialog.AddChoice
        },
        onSettings = {
            scope.launch { drawer.close() }
            vm.show(Screen.Settings)
        },
        onEdit = { dialog = MainDialog.Edit(it) },
        onRemove = { dialog = MainDialog.Remove(it) },
        onRepick = { pickers.repick(it.key) },
        onTrash = {
            scope.launch { drawer.close() }
            vm.show(Screen.Trash(it.key))
        },
        onHealth = {
            scope.launch { drawer.close() }
            vm.show(Screen.Health)
        },
        onConflicts = {
            scope.launch { drawer.close() }
            vm.show(Screen.Conflicts(it.key))
        },
        onRefresh = { vm.refreshNow(it.key) },
        onReadOnly = { c, on -> vm.setReadOnly(c.key, on) },
    )

    if (s.calendars.isEmpty() && s.loadedOnce) {
        NoCalendars(onPick = pickers.addFolder, onCreate = { dialog = MainDialog.NewCalendar }, snackbar = snackbar)
    } else if (permanent) {
        PermanentNavigationDrawer(drawerContent = {
            PermanentDrawerSheet(Modifier.width(320.dp)) { CalendarDrawerContent(s.calendars, s.selected, actions) }
        }) {
            MainScaffold(vm, s, snackbar, showMenu = false, onMenu = {}, pickers)
        }
    } else {
        ModalNavigationDrawer(drawerState = drawer, drawerContent = {
            ModalDrawerSheet { CalendarDrawerContent(s.calendars, s.selected, actions) }
        }) {
            MainScaffold(vm, s, snackbar, showMenu = true, onMenu = { scope.launch { drawer.open() } }, pickers)
        }
    }

    when (val d = dialog) {
        null -> Unit
        MainDialog.AddChoice -> AddCalendarDialog(
            onPick = { dialog = null; pickers.addFolder() },
            onCreate = { dialog = MainDialog.NewCalendar },
            onSubscribe = { dialog = MainDialog.Subscribe },
            onDismiss = { dialog = null },
        )
        MainDialog.Subscribe -> SubscribeDialog(
            onConfirm = { url, name, color, minutes -> dialog = null; pickers.newSubscription(url, name, color, minutes) },
            onDismiss = { dialog = null },
        )
        MainDialog.NewCalendar -> CalendarInfoDialog(
            title = stringResource(R.string.new_calendar),
            confirm = stringResource(R.string.choose_folder),
            initialName = "",
            initialColor = CalendarColors.first(),
            onConfirm = { name, color -> dialog = null; pickers.newCalendar(name, color) },
            onDismiss = { dialog = null },
            hint = stringResource(R.string.new_calendar_hint),
        )
        is MainDialog.Edit -> CalendarInfoDialog(
            title = stringResource(R.string.rename_recolor),
            confirm = stringResource(R.string.save),
            initialName = d.entry.name,
            initialColor = d.entry.shownColor,
            onConfirm = { name, color -> dialog = null; vm.updateCalendar(d.entry.key, name, color) },
            onDismiss = { dialog = null },
        )
        is MainDialog.Remove -> ConfirmDialog(
            title = stringResource(R.string.remove_calendar),
            text = stringResource(R.string.remove_calendar_text, d.entry.name),
            confirm = stringResource(R.string.remove),
            onConfirm = { dialog = null; vm.removeCalendar(d.entry.key) },
            onDismiss = { dialog = null },
        )
    }
}

@Composable
private fun NoCalendars(onPick: () -> Unit, onCreate: () -> Unit, snackbar: SnackbarHostState) {
    Scaffold(snackbarHost = { SnackbarHost(snackbar) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).padding(24.dp), verticalArrangement = Arrangement.Center) {
            AppTile(72.dp)
            Spacer(Modifier.height(20.dp))
            Text(stringResource(R.string.app_name), style = MaterialTheme.typography.headlineMedium)
            Spacer(Modifier.height(12.dp))
            Text(stringResource(R.string.no_folder_hint), style = MaterialTheme.typography.bodyLarge)
            Spacer(Modifier.height(24.dp))
            Button(onClick = onPick, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.pick_folder)) }
            Spacer(Modifier.height(8.dp))
            OutlinedButton(onClick = onCreate, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.create_calendar)) }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MainScaffold(vm: AgendaViewModel, s: MainState, snackbar: SnackbarHostState, showMenu: Boolean, onMenu: () -> Unit, pickers: Pickers) {
    val title = when (s.selected) {
        CalendarStore.ALL -> stringResource(R.string.all_calendars)
        else -> s.nameOf(s.selected).ifBlank { stringResource(R.string.app_name) }
    }
    val health by vm.health.collectAsState()
    Scaffold(
        topBar = {
            val locale = currentLocale()
            val range = rangeFor(s.mode, s.anchor, vm.firstDayOfWeek)
            TopAppBar(
                title = {
                    Column {
                        Text(if (s.tab == Tab.TASKS) stringResource(R.string.tasks_for, title) else title, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        if (s.tab == Tab.CALENDAR) {
                            Text(rangeTitle(s.mode, s.anchor, range, locale), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)
                        }
                    }
                },
                navigationIcon = { if (showMenu) IconButton(onClick = onMenu) { Icon(Icons.Filled.Menu, stringResource(R.string.calendars)) } },
                actions = {
                    if (s.tab == Tab.CALENDAR) {
                        BarButton(Icons.AutoMirrored.Filled.KeyboardArrowLeft, R.string.previous) { vm.step(-1) }
                        BarButton(Icons.AutoMirrored.Filled.KeyboardArrowRight, R.string.next) { vm.step(1) }
                        BarButton(AppIcons.Today, R.string.today, vm::goToday)
                        ViewSwitcher(s.mode, vm::setMode)
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background, scrolledContainerColor = MaterialTheme.colorScheme.background),
            )
        },
        bottomBar = {
            NavigationBar {
                NavigationBarItem(
                    selected = s.tab == Tab.CALENDAR, onClick = { vm.setTab(Tab.CALENDAR) },
                    icon = { Icon(Icons.Filled.DateRange, null) }, label = { Text(stringResource(R.string.tab_calendar)) },
                )
                NavigationBarItem(
                    selected = s.tab == Tab.TASKS, onClick = { vm.setTab(Tab.TASKS) },
                    icon = { Icon(Icons.Filled.Check, null) }, label = { Text(stringResource(R.string.tab_tasks)) },
                )
            }
        },
        floatingActionButton = {
            FloatingActionButton(onClick = { if (s.tab == Tab.TASKS) vm.newTask() else vm.newEvent() }) {
                Icon(Icons.Filled.Add, stringResource(if (s.tab == Tab.TASKS) R.string.new_task else R.string.new_event))
            }
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
        if (s.calendars.isNotEmpty()) HealthBanner(health.problems) { vm.show(Screen.Health) }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            val unavailable = s.calendars.firstOrNull { it.key == s.selected && !it.available }
            when {
                unavailable != null -> Unavailable(unavailable, onPick = { pickers.repick(unavailable.key) })
                s.loading && !s.loadedOnce -> CircularProgressIndicator(Modifier.align(Alignment.Center))
                s.tab == Tab.TASKS -> TasksView(vm, s)
                else -> CalendarViews(vm, s)
            }
        }
        }
    }
}

@Composable
private fun Unavailable(c: CalendarEntry, onPick: () -> Unit) {
    Column(Modifier.fillMaxSize().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
        Icon(Icons.Filled.Warning, null, Modifier.size(56.dp), tint = MaterialTheme.colorScheme.error)
        Spacer(Modifier.height(12.dp))
        Text(c.name, style = MaterialTheme.typography.titleLarge)
        Spacer(Modifier.height(8.dp))
        Text(stringResource(R.string.calendar_unavailable, c.error.orEmpty()), color = MaterialTheme.colorScheme.error, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        Spacer(Modifier.height(20.dp))
        Button(onClick = onPick) { Text(stringResource(R.string.pick_again)) }
    }
}

@Composable
private fun BarButton(icon: ImageVector, @StringRes label: Int, onClick: () -> Unit) {
    IconButton(onClick = onClick, modifier = Modifier.size(40.dp)) { Icon(icon, stringResource(label)) }
}

/** The view picker: an icon button showing the current view, opening a menu with an icon per view. */
@Composable
private fun ViewSwitcher(mode: ViewMode, onPick: (ViewMode) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { open = true }, modifier = Modifier.size(40.dp)) { Icon(viewIcon(mode), stringResource(R.string.view_switch)) }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            for (m in ViewMode.entries) {
                val on = m == mode
                DropdownMenuItem(
                    text = { Text(viewLabel(m), color = if (on) MaterialTheme.colorScheme.primary else Color.Unspecified) },
                    leadingIcon = { Icon(viewIcon(m), null, tint = if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant) },
                    onClick = { open = false; onPick(m) },
                )
            }
        }
    }
}

private fun viewIcon(m: ViewMode): ImageVector = when (m) {
    ViewMode.AGENDA -> AppIcons.ViewAgenda
    ViewMode.DAY -> AppIcons.ViewDay
    ViewMode.THREE_DAY -> AppIcons.ViewColumn
    ViewMode.WEEK -> AppIcons.ViewWeek
    ViewMode.MONTH -> AppIcons.ViewModule
}

@Composable
private fun viewLabel(m: ViewMode): String = stringResource(
    when (m) {
        ViewMode.AGENDA -> R.string.view_agenda
        ViewMode.DAY -> R.string.view_day
        ViewMode.THREE_DAY -> R.string.view_three_day
        ViewMode.WEEK -> R.string.view_week
        ViewMode.MONTH -> R.string.view_month
    },
)

/** The chosen view; a horizontal swipe steps to the previous or next range. */
@Composable
private fun CalendarViews(vm: AgendaViewModel, s: MainState) {
    val range = rangeFor(s.mode, s.anchor, vm.firstDayOfWeek)
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    Column(Modifier.fillMaxSize()) {
        s.note?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(horizontal = 16.dp)) }
        Box(
            Modifier.weight(1f).fillMaxWidth().pointerInput(s.mode, rtl) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val fromStart = if (rtl) size.width - down.position.x else down.position.x
                    // Left unconsumed, a drag from the start edge reaches the drawer, as on the Tasks page.
                    if (leavesToDrawer(fromStart, DRAWER_EDGE.toPx())) return@awaitEachGesture
                    var dx = 0f
                    val start = awaitHorizontalTouchSlopOrCancellation(down.id) { change, over ->
                        change.consume()
                        dx += over
                    } ?: return@awaitEachGesture
                    horizontalDrag(start.id) { change ->
                        dx += change.positionChange().x
                        change.consume()
                    }
                    val step = swipeStep(dx, SWIPE_PX)
                    if (step != 0) vm.step(step)
                }
            },
        ) {
            AnimatedContent(targetState = s.mode, transitionSpec = { fadeIn(tween(160)) togetherWith fadeOut(tween(120)) }, label = "view") { mode ->
                when (mode) {
                    ViewMode.AGENDA -> AgendaListView(vm, s, range)
                    ViewMode.DAY, ViewMode.THREE_DAY, ViewMode.WEEK -> TimeGridView(vm, s, range)
                    ViewMode.MONTH -> MonthView(vm, s, range)
                }
            }
        }
    }
}

private const val SWIPE_PX = 160f
private val DRAWER_EDGE = 32.dp
