package com.localagenda.app.widget

import android.content.Context
import android.util.Log
import com.localagenda.app.data.CalendarStore
import com.localagenda.app.deviceZone
import com.localagenda.app.ffi.AgendaCalendar
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.decodeRows
import com.localagenda.app.logic.encodeRows
import com.localagenda.app.logic.NextRow
import com.localagenda.app.logic.nextRows
import java.time.Instant
import java.time.ZoneId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import androidx.glance.appwidget.updateAll

/** A calendar the widget reads: its key, its color (`#RRGGBB`) and the open core calendar. */
class WidgetCal(val key: String, val color: String, val cal: AgendaCalendar)

/** The rows the widget draws, kept in preferences so drawing never opens a calendar folder. */
class NextStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("agenda_widget", Context.MODE_PRIVATE)

    fun read(): List<NextRow> = prefs.getString(KEY, null)?.let(::decodeRows).orEmpty()

    fun write(rows: List<NextRow>) = prefs.edit().putString(KEY, encodeRows(rows)).apply()

    private companion object {
        const val KEY = "rows"
    }
}

object NextUpdater {
    private const val TAG = "NextUpdater"

    /**
     * Rebuild the widget from [cals] (only the one [selected] in the app, or all of them) and redraw it. Called after
     * a read of the calendars: when the app loads or saves, and every 15 minutes by the refresh worker.
     * Never throws: a widget that is a little stale is better than a failed save.
     */
    fun refresh(context: Context, cals: List<WidgetCal>, selected: String?) {
        try {
            val zone: ZoneId = deviceZone()
            val now = System.currentTimeMillis()
            val from = Instant.ofEpochMilli(now).atZone(zone).toLocalDate().atStartOfDay(zone).toInstant()
            val to = from.plusSeconds(3L * 24 * 3600)
            val chosen = cals.filter { selected == null || selected == CalendarStore.ALL || it.key == selected }
            val occs = chosen.flatMap { c -> c.cal.eventsBetween(from.toString(), to.toString(), zone.id).occurrences.map { Occ(c.key, it) } }
            val colors = chosen.associate { it.key to it.color }
            NextStore(context).write(nextRows(occs, { colors[it] ?: "#6366F1" }, now, zone))
            runBlocking { NextWidget().updateAll(context) }
        } catch (e: Exception) {
            if (e is CancellationException) throw e
            Log.e(TAG, "cannot refresh the widget", e)
        }
    }

}
