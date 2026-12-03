package com.localagenda.app.logic

import java.time.LocalDate
import java.time.ZoneOffset
import java.time.format.DateTimeParseException

// ── The mirror in the system calendar: the pure part ────────────────────────────────────────────
// The provider side (mirror/SystemMirror) reads what is there, asks these functions what to change
// and writes only that. Recurring events go in as their occurrences (see mirrorWindow), so every row
// is a plain event: the system calendar, the widget, the watch and other calendar apps show exactly
// what Local Agenda's own views show, with no second recurrence engine in between.

/** How far back the mirror keeps occurrences. */
const val MIRROR_PAST_DAYS = 60L

/** How far ahead the mirror lays occurrences out; the periodic worker moves the window forward. */
const val MIRROR_AHEAD_DAYS = 366L

private const val DAY_MS = 24L * 60 * MINUTE_MS

/** The time span the mirror covers around [nowMs], as epoch milliseconds (end exclusive). */
data class MirrorWindow(val fromMs: Long, val toMs: Long)

fun mirrorWindow(nowMs: Long): MirrorWindow = MirrorWindow(nowMs - MIRROR_PAST_DAYS * DAY_MS, nowMs + MIRROR_AHEAD_DAYS * DAY_MS)

/** One Local Agenda calendar as a system calendar: [key] is the app's calendar key, [color] is ARGB. */
data class MirrorCalendar(val key: String, val name: String, val color: Int)

/**
 * One occurrence as a system-calendar event. [syncId] names it inside its calendar (uid and start).
 * An all-day event is stored the way the provider wants it: UTC midnights and the zone `UTC`.
 */
data class MirrorEvent(
    val syncId: String,
    val title: String,
    val startMs: Long,
    val endMs: Long,
    val allDay: Boolean,
    val timeZone: String,
    val location: String?,
    val notes: String?,
)

/** A row already in the provider, with its row id. */
data class Stored<T>(val id: Long, val row: T)

/** What to change so the provider holds exactly what is wanted. */
data class MirrorPlan<T>(val inserts: List<T>, val updates: List<Stored<T>>, val deletes: List<Long>) {
    val isEmpty: Boolean get() = inserts.isEmpty() && updates.isEmpty() && deletes.isEmpty()
}

/**
 * Compare what the provider [have]s with what should be there ([want]), matching rows by [keyOf].
 * A row nobody wants, and every extra copy of a key, is deleted; a row whose content differs is
 * updated in place (its id is kept); a wanted row with no match is inserted. When [want] holds a
 * key twice, the first one counts.
 */
fun <T> planMirror(have: List<Stored<T>>, want: List<T>, keyOf: (T) -> String): MirrorPlan<T> {
    val wanted = LinkedHashMap<String, T>()
    for (w in want) wanted.putIfAbsent(keyOf(w), w)
    val matched = HashSet<String>()
    val updates = ArrayList<Stored<T>>()
    val deletes = ArrayList<Long>()
    for (h in have) {
        val key = keyOf(h.row)
        val target = wanted[key]
        if (target == null || !matched.add(key)) {
            deletes += h.id
        } else if (target != h.row) {
            updates += Stored(h.id, target)
        }
    }
    val inserts = wanted.filterKeys { it !in matched }.values.toList()
    return MirrorPlan(inserts, updates, deletes)
}

fun planCalendars(have: List<Stored<MirrorCalendar>>, want: List<MirrorCalendar>): MirrorPlan<MirrorCalendar> = planMirror(have, want) { it.key }

fun planEvents(have: List<Stored<MirrorEvent>>, want: List<MirrorEvent>): MirrorPlan<MirrorEvent> = planMirror(have, want) { it.syncId }

/** The name of one occurrence inside its system calendar: a series has one row per start. */
fun occurrenceSyncId(uid: String, startMs: Long): String = "$uid@$startMs"

/**
 * One occurrence as laid out by the core, as the event the provider stores. For an all-day event
 * [start] and [end] are wire dates (end exclusive); for a timed one the instants [startMs] and
 * [endMs] count and [zone] is the device zone. Blank text becomes `null`, as the provider gives it
 * back, so an unchanged event compares equal. Returns `null` for an all-day date that does not parse.
 */
fun mirrorEvent(
    uid: String,
    title: String,
    allDay: Boolean,
    start: String,
    end: String,
    startMs: Long,
    endMs: Long,
    location: String?,
    notes: String?,
    zone: String,
): MirrorEvent? {
    val loc = location?.takeIf { it.isNotBlank() }
    val text = notes?.takeIf { it.isNotBlank() }
    if (!allDay) {
        return MirrorEvent(occurrenceSyncId(uid, startMs), title, startMs, maxOf(startMs, endMs), false, zone, loc, text)
    }
    val first = parseDate(start) ?: return null
    // An all-day event lasts at least its own day.
    val last = parseDate(end)?.takeIf { it.isAfter(first) } ?: first.plusDays(1)
    val from = first.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
    val to = last.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
    // Named by its UTC midnight, so a change of the device zone does not rename the row.
    return MirrorEvent(occurrenceSyncId(uid, from), title, from, to, true, "UTC", loc, text)
}

private fun parseDate(text: String): LocalDate? = try {
    LocalDate.parse(text.take(10))
} catch (e: DateTimeParseException) {
    null
}

/** `#RRGGBB` (or `#AARRGGBB`) as an opaque ARGB int; `null` when it is not a color. */
fun colorArgb(hex: String?): Int? {
    val digits = hex?.trim()?.removePrefix("#") ?: return null
    if (digits.length != 6 && digits.length != 8) return null
    val value = digits.toLongOrNull(16) ?: return null
    return (0xFF000000L or (value and 0xFFFFFFL)).toInt()
}
