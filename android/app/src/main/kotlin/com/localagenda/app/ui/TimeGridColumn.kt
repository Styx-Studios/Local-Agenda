package com.localagenda.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.R
import com.localagenda.app.logic.Occ
import com.localagenda.app.logic.Seg
import com.localagenda.app.logic.frameOf
import com.localagenda.app.logic.layoutColumns
import com.localagenda.app.logic.segmentOn
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

val HOUR_HEIGHT = 56.dp
val GUTTER = 60.dp
private const val TALL_BLOCK_MINUTES = 50

/** The hour labels, each sitting on its line (the first, midnight, is left out). */
@Composable
fun HourGutter(locale: java.util.Locale) {
    Column(Modifier.width(GUTTER)) {
        for (h in 0 until 24) {
            Text(
                if (h == 0) "" else formatTime(LocalTime.of(h, 0), locale),
                fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, softWrap = false,
                modifier = Modifier.height(HOUR_HEIGHT).width(GUTTER).padding(end = 6.dp).offset(y = (-7).dp),
                textAlign = TextAlign.End,
            )
        }
    }
}

/** One day: the hour lines, the weekend tint, the current-time line and the events side by side where they overlap. */
@Composable
fun DayColumn(vm: AgendaViewModel, s: MainState, day: LocalDate, items: List<Occ>, zone: ZoneId, isToday: Boolean, weekend: Boolean, modifier: Modifier) {
    val line = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f)
    val nowColor = MaterialTheme.colorScheme.error
    val tint = weekendTint()
    val segs = remember(items, day) { items.map { segmentOn(it, day, zone) ?: Seg(0, 0) } }
    val placed = remember(segs) { layoutColumns(segs) }
    val density = androidx.compose.ui.platform.LocalDensity.current
    val haptic = androidx.compose.ui.platform.LocalHapticFeedback.current
    BoxWithConstraints(
        modifier.height(HOUR_HEIGHT * 24).background(if (weekend) tint else androidx.compose.ui.graphics.Color.Transparent)
            .pointerInput(day) {
                detectTapGestures(onLongPress = { at ->
                    haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.LongPress)
                    val minutes = (at.y / HOUR_HEIGHT.toPx() * 60).toInt().coerceIn(0, 24 * 60 - 1)
                    vm.newEventAt(day, LocalTime.of(minutes / 60, minutes % 60))
                })
            }.drawBehind {
            val hourPx = HOUR_HEIGHT.toPx()
            for (h in 0 until 24) drawLine(line, Offset(0f, h * hourPx), Offset(size.width, h * hourPx), strokeWidth = 1f)
            drawLine(line, Offset(0f, 0f), Offset(0f, size.height), strokeWidth = 1f)
            if (isToday) {
                val now = ZonedDateTime.now(zone)
                val y = (now.hour * 60 + now.minute) / 60f * hourPx
                drawCircle(nowColor, radius = with(density) { 4.dp.toPx() }, center = Offset(0f, y))
                drawLine(nowColor, Offset(0f, y), Offset(size.width, y), strokeWidth = with(density) { 2.dp.toPx() })
            }
        },
    ) {
        val bg = MaterialTheme.colorScheme.background
        // Column order = draw order, so a later block of a cascade sits on top of the earlier ones.
        for (p in placed.sortedBy { it.col }) {
            val o = items[p.index]
            val fr = frameOf(p)
            val width: Dp = maxWidth * fr.width
            val edge = if (p.cols > 2) Modifier.border(1.5.dp, bg, RoundedCornerShape(6.dp)) else Modifier
            EventBlock(vm, s, o, segs[p.index], zone, width, Modifier.offset(x = maxWidth * fr.offset, y = HOUR_HEIGHT * (segs[p.index].startMin / 60f)).width(width).then(edge))
        }
    }
}

@Composable
private fun EventBlock(vm: AgendaViewModel, s: MainState, o: Occ, seg: Seg, zone: ZoneId, width: Dp, modifier: Modifier) {
    val color = parseColor(s.colorOf(o.calendar))
    val text = onCalendarColor(color)
    val title = o.rec.title.ifBlank { stringResource(R.string.no_title) }
    val time = occurrenceTime(o.rec, zone, currentLocale())
    val tall = seg.endMin - seg.startMin >= TALL_BLOCK_MINUTES && width >= 52.dp
    val showText = width >= 30.dp
    Column(
        modifier.height(HOUR_HEIGHT * ((seg.endMin - seg.startMin) / 60f)).padding(horizontal = 1.dp, vertical = 1.dp)
            .clip(RoundedCornerShape(6.dp)).background(color).clickable { vm.openOccurrence(o) }
            .semantics(mergeDescendants = true) { contentDescription = "$title, $time" }
            .padding(horizontal = 4.dp, vertical = 2.dp),
    ) {
        if (showText) Text(title, color = text, fontSize = if (width < 60.dp) 10.sp else 11.sp, lineHeight = 12.sp, fontWeight = FontWeight.Medium, maxLines = if (tall && width >= 80.dp) 2 else 1, softWrap = width >= 80.dp, overflow = TextOverflow.Ellipsis)
        if (tall) Text(time, color = text.copy(alpha = 0.85f), fontSize = 9.sp, lineHeight = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
