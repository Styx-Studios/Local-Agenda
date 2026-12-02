package com.localagenda.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.localagenda.app.AgendaViewModel
import com.localagenda.app.MainState
import com.localagenda.app.logic.DateRange
import com.localagenda.app.logic.groupByDay
import java.time.LocalDate

private const val TITLES_FROM_DP = 600

/** A month grid of whole weeks: dots on a phone, titles from tablet width; a tap opens the day. */
@Composable
fun MonthView(vm: AgendaViewModel, s: MainState, range: DateRange) {
    val zone = vm.zoneId
    val locale = currentLocale()
    val grouped = remember(s.occurrences, range) { groupByDay(s.occurrences, range, zone) }
    val today = LocalDate.now(zone)
    val titles = LocalConfiguration.current.screenWidthDp >= TITLES_FROM_DP
    val weeks = range.days.chunked(7)
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth()) {
            for (d in weeks.first()) {
                Text(formatWeekday(d, locale), Modifier.weight(1f), style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
            }
        }
        for (week in weeks) {
            Row(Modifier.weight(1f).fillMaxWidth()) {
                for (day in week) {
                    val items = grouped[day].orEmpty()
                    Column(
                        Modifier.weight(1f).fillMaxSize()
                            .border(0.5.dp, MaterialTheme.colorScheme.outlineVariant)
                            .clickable { vm.openDay(day) }
                            .padding(2.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        val inMonth = day.month == s.anchor.month
                        val isToday = day == today
                        Text(
                            day.dayOfMonth.toString(),
                            style = MaterialTheme.typography.labelMedium,
                            color = when {
                                isToday -> MaterialTheme.colorScheme.onPrimary
                                inMonth -> MaterialTheme.colorScheme.onSurface
                                else -> MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.5f)
                            },
                            modifier = Modifier.clip(CircleShape).background(if (isToday) MaterialTheme.colorScheme.primary else Color.Transparent).padding(horizontal = 6.dp, vertical = 1.dp),
                        )
                        if (titles) {
                            for (o in items.take(3)) {
                                Text(
                                    o.rec.title, color = Color.White, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(3.dp)).background(parseColor(s.colorOf(o.calendar))).padding(horizontal = 3.dp),
                                )
                            }
                            if (items.size > 3) Text("+${items.size - 3}", fontSize = 10.sp)
                        } else {
                            Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                                for (o in items.take(4)) ColorDot(parseColor(s.colorOf(o.calendar)), 6.dp)
                            }
                        }
                    }
                }
            }
        }
    }
}
