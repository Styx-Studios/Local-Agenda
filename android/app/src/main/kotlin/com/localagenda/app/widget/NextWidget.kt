package com.localagenda.app.widget

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.text.format.DateFormat
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.lazy.LazyColumn
import androidx.glance.appwidget.lazy.items
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.updateAll
import androidx.glance.background
import androidx.glance.color.ColorProvider
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import com.localagenda.app.MainActivity
import com.localagenda.app.R
import com.localagenda.app.alarm.Notifier
import com.localagenda.app.logic.NextRow
import com.localagenda.app.logic.formatClock
import java.time.Instant
import java.time.ZoneId
import java.util.Locale

private val Surface = ColorProvider(day = Color(0xFFFBF8FF), night = Color(0xFF1F1F25))
private val OnSurface = ColorProvider(day = Color(0xFF1B1B21), night = Color(0xFFE4E1E9))
private val Muted = ColorProvider(day = Color(0xFF46464F), night = Color(0xFFC7C5D0))
private val Accent = ColorProvider(day = Color(0xFF4F46E5), night = Color(0xFFC2C1FF))

/** The "Next" widget: today's and tomorrow's events of the calendar the app shows (or all), a tap opens the event. */
class NextWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val rows = NextStore(context).read()
        val is24 = DateFormat.is24HourFormat(context)
        val labels = Labels(context.getString(R.string.today), context.getString(R.string.tomorrow), context.getString(R.string.all_day))
        provideContent { Content(context, rows, is24, labels) }
    }
}

class NextWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = NextWidget()
}

private class Labels(val today: String, val tomorrow: String, val allDay: String)

private sealed interface Line {
    data class Header(val text: String) : Line
    data class Item(val row: NextRow) : Line
}

private fun lines(rows: List<NextRow>, labels: Labels): List<Line> {
    val out = ArrayList<Line>()
    var last: Boolean? = null
    for (r in rows) {
        if (r.tomorrow != last) out += Line.Header(if (r.tomorrow) labels.tomorrow else labels.today)
        last = r.tomorrow
        out += Line.Item(r)
    }
    return out
}

@androidx.compose.runtime.Composable
private fun Content(context: Context, rows: List<NextRow>, is24: Boolean, labels: Labels) {
    val zone = ZoneId.systemDefault()
    val locale = Locale.getDefault()
    Column(GlanceModifier.fillMaxSize().background(Surface).cornerRadius(20.dp).padding(12.dp)) {
        Text(context.getString(R.string.widget_title), style = TextStyle(color = Accent, fontSize = 13.sp, fontWeight = FontWeight.Medium))
        Spacer(GlanceModifier.height(6.dp))
        if (rows.isEmpty()) {
            Text(context.getString(R.string.empty_title), style = TextStyle(color = Muted, fontSize = 14.sp))
        } else {
            LazyColumn(GlanceModifier.fillMaxSize()) {
                items(lines(rows, labels)) { line ->
                    when (line) {
                        is Line.Header -> Text(line.text, style = TextStyle(color = Muted, fontSize = 11.sp, fontWeight = FontWeight.Medium), modifier = GlanceModifier.padding(top = 6.dp, bottom = 2.dp))
                        is Line.Item -> ItemRow(context, line.row, is24, zone, locale, labels)
                    }
                }
            }
        }
    }
}

@androidx.compose.runtime.Composable
private fun ItemRow(context: Context, r: NextRow, is24: Boolean, zone: ZoneId, locale: Locale, labels: Labels) {
    val time = if (r.allDay) labels.allDay else formatClock(Instant.ofEpochMilli(r.startMs).atZone(zone).toLocalTime(), locale, is24)
    val open = Intent(context, MainActivity::class.java)
        .setData(Uri.parse("localagenda://event/${Uri.encode(r.calendar)}/${Uri.encode(r.uid)}"))
        .putExtra(Notifier.EXTRA_CALENDAR, r.calendar).putExtra(Notifier.EXTRA_UID, r.uid)
    Row(GlanceModifier.fillMaxWidth().padding(vertical = 3.dp).clickable(actionStartActivity(open)), verticalAlignment = Alignment.CenterVertically) {
        Box(GlanceModifier.width(4.dp).height(28.dp).background(ColorProvider(color(r.color), color(r.color))).cornerRadius(2.dp)) {}
        Spacer(GlanceModifier.width(8.dp))
        Column {
            Text(r.title.ifBlank { "—" }, maxLines = 1, style = TextStyle(color = OnSurface, fontSize = 14.sp, fontWeight = FontWeight.Medium))
            Text(time, style = TextStyle(color = Muted, fontSize = 11.sp))
        }
    }
}

private fun color(hex: String): Color = runCatching { Color(android.graphics.Color.parseColor(hex)) }.getOrDefault(Color(0xFF6366F1))
