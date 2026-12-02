package com.localagenda.app.logic

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

/** How a stored time relates to a zone (see the bridge docs: floating, `[Zone]`, `Z`). */
sealed interface Tz {
    data object Floating : Tz
    data object Utc : Tz
    data class Zoned(val id: String) : Tz
}

/** A wire string taken apart: a date, a time (`null` for an all-day date) and the zone kind. */
data class WireWhen(val date: LocalDate, val time: LocalTime?, val tz: Tz)

private val DATE_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd")
private val DATETIME_FMT = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss")

/** Parse a wire time (`2026-12-01`, `...T09:00:00`, `...[Zone]`, `...Z`); `null` when it is none of them. */
fun parseWire(s: String): WireWhen? = runCatching {
    val t = s.trim()
    when {
        t.endsWith("]") -> {
            val (local, zone) = t.dropLast(1).split('[', limit = 2).takeIf { it.size == 2 && it[1].isNotEmpty() } ?: return null
            val dt = LocalDateTime.parse(local, DATETIME_FMT)
            WireWhen(dt.toLocalDate(), dt.toLocalTime(), Tz.Zoned(zone))
        }
        t.endsWith("Z") -> {
            val dt = LocalDateTime.parse(t.dropLast(1), DATETIME_FMT)
            WireWhen(dt.toLocalDate(), dt.toLocalTime(), Tz.Utc)
        }
        t.length == 10 -> WireWhen(LocalDate.parse(t, DATE_FMT), null, Tz.Floating)
        else -> {
            val dt = LocalDateTime.parse(t, DATETIME_FMT)
            WireWhen(dt.toLocalDate(), dt.toLocalTime(), Tz.Floating)
        }
    }
}.getOrNull()

fun wireDate(d: LocalDate): String = d.format(DATE_FMT)

/** A wall-clock time as a wire string in [tz] (`null`: floating). */
fun wireDateTime(date: LocalDate, time: LocalTime, tz: String?): String {
    val base = LocalDateTime.of(date, time.withSecond(0).withNano(0)).format(DATETIME_FMT)
    return if (tz == null) base else "$base[$tz]"
}

/** A UTC instant as a wire string (`2026-12-01T12:00:00Z`). */
fun wireInstant(instant: java.time.Instant): String =
    LocalDateTime.ofInstant(instant, ZoneOffset.UTC).format(DATETIME_FMT) + "Z"

/**
 * The wall clock to show for a stored time: a `Z` time is converted to [device]; a named zone and
 * a floating time are shown as written. The second value is the zone to write back (`null` = floating).
 */
fun localView(w: WireWhen, device: ZoneId): Pair<LocalDateTime, String?> {
    val time = w.time ?: LocalTime.MIDNIGHT
    return when (val tz = w.tz) {
        Tz.Floating -> LocalDateTime.of(w.date, time) to null
        is Tz.Zoned -> LocalDateTime.of(w.date, time) to tz.id
        Tz.Utc -> LocalDateTime.of(w.date, time).atOffset(ZoneOffset.UTC).atZoneSameInstant(device).toLocalDateTime() to device.id
    }
}
