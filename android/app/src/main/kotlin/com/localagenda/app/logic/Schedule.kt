package com.localagenda.app.logic

import org.json.JSONArray
import org.json.JSONObject

/** Where an alarm came from: a reminder of an event, a snooze, or the health screen's test. */
enum class AlarmKind { EVENT, SNOOZE, TEST }

/**
 * One thing to fire at [at] (epoch ms). Everything the notification needs is carried here, so firing
 * never has to open a calendar folder (before the first unlock the folders cannot be read).
 */
data class Alarm(
    val id: String,
    val at: Long,
    val title: String,
    val calendar: String,
    val calendarName: String,
    val uid: String,
    val eventStartMs: Long,
    val allDay: Boolean,
    /** Ring (alarm sound, full screen) instead of a plain notification. */
    val ring: Boolean,
    val kind: AlarmKind,
)

/** What the planner needs of one occurrence: where it is, when it starts and its reminders (minutes before the start). */
data class ReminderSource(
    val calendar: String,
    val calendarName: String,
    val ring: Boolean,
    val uid: String,
    val title: String,
    val startMs: Long,
    val allDay: Boolean,
    val reminders: List<Int>,
)

const val MINUTE_MS = 60_000L
const val HORIZON_MS = 7L * 24 * 60 * MINUTE_MS
const val SCHEDULE_CAP = 200

/** A reminder that fired more than this after its time is "late" (shown on the health screen). */
const val LATE_AFTER_MS = 2 * MINUTE_MS

/** A reminder missed while the phone was off is still shown if it is not older than this; older ones are dropped. */
const val MISSED_GRACE_MS = 60 * MINUTE_MS

const val SNOOZE_MS = 10 * MINUTE_MS

/**
 * The reminders to arm: those of [sources] that fall after [now] and within [horizonMs], earliest
 * first, at most [cap]. Two reminders of one occurrence that land on the same instant count once.
 */
fun planReminders(sources: List<ReminderSource>, now: Long, horizonMs: Long = HORIZON_MS, cap: Int = SCHEDULE_CAP): List<Alarm> {
    val seen = HashSet<String>()
    val out = ArrayList<Alarm>()
    for (s in sources) {
        for (minutes in s.reminders) {
            val at = s.startMs - minutes * MINUTE_MS
            if (at <= now || at > now + horizonMs) continue
            val id = "${s.calendar}|${s.uid}|${s.startMs}|$at"
            if (!seen.add(id)) continue
            out += Alarm(id, at, s.title, s.calendar, s.calendarName, s.uid, s.startMs, s.allDay, s.ring, AlarmKind.EVENT)
        }
    }
    out.sortWith(compareBy<Alarm>({ it.at }, { it.title.lowercase() }, { it.id }))
    return if (out.size > cap) out.subList(0, cap).toList() else out
}

/**
 * The new schedule from a fresh plan and the one stored: the plan replaces the stored reminders of
 * events (an edit moved or removed them), but snoozes and tests stay, and so does a stored reminder
 * that is already due and not too old (it was not fired yet; the caller fires it now).
 */
fun mergeSchedule(fresh: List<Alarm>, stored: List<Alarm>, now: Long, cap: Int = SCHEDULE_CAP): List<Alarm> {
    val keep = stored.filter { it.kind != AlarmKind.EVENT || (it.at <= now && now - it.at <= MISSED_GRACE_MS) }
    val ids = HashSet<String>()
    val merged = (keep + fresh).filter { ids.add(it.id) }.sortedWith(compareBy({ it.at }, { it.id }))
    // The cap never drops what is already due or a snooze/test: those are few and must not be lost.
    val firm = merged.filter { it.kind != AlarmKind.EVENT || it.at <= now }
    val rest = merged.filter { it.kind == AlarmKind.EVENT && it.at > now }.take((cap - firm.size).coerceAtLeast(0))
    return (firm + rest).sortedWith(compareBy({ it.at }, { it.id }))
}

/** The alarms due at [now], and the rest. A due one older than [MISSED_GRACE_MS] is in neither: it is dropped. */
data class Due(val fire: List<Alarm>, val rest: List<Alarm>)

fun splitDue(schedule: List<Alarm>, now: Long): Due {
    val fire = ArrayList<Alarm>()
    val rest = ArrayList<Alarm>()
    for (a in schedule) {
        when {
            a.at > now -> rest += a
            now - a.at <= MISSED_GRACE_MS -> fire += a
        }
    }
    return Due(fire, rest)
}

fun isLate(at: Long, firedAt: Long): Boolean = firedAt - at > LATE_AFTER_MS

/** A snooze of [from] that fires at [now] + [SNOOZE_MS]. */
fun snoozed(from: Alarm, now: Long): Alarm =
    from.copy(id = "snooze|${from.uid}|${now + SNOOZE_MS}", at = now + SNOOZE_MS, kind = AlarmKind.SNOOZE)

// ── Storage format (JSON) ────────────────────────────────────────────────────────────────────────

fun encodeSchedule(list: List<Alarm>): String {
    val array = JSONArray()
    for (a in list) {
        array.put(
            JSONObject().put("id", a.id).put("at", a.at).put("title", a.title).put("cal", a.calendar).put("calName", a.calendarName)
                .put("uid", a.uid).put("start", a.eventStartMs).put("allDay", a.allDay).put("ring", a.ring).put("kind", a.kind.name),
        )
    }
    return array.toString()
}

/** The stored schedule; an entry that cannot be read is skipped (the rest of the schedule still works). */
fun decodeSchedule(text: String): List<Alarm> {
    val array = try { JSONArray(text) } catch (e: org.json.JSONException) { return emptyList() }
    val out = ArrayList<Alarm>()
    for (i in 0 until array.length()) {
        val o = array.optJSONObject(i) ?: continue
        val kind = AlarmKind.entries.firstOrNull { it.name == o.optString("kind") } ?: continue
        if (!o.has("id") || !o.has("at")) continue
        out += Alarm(
            o.getString("id"), o.getLong("at"), o.optString("title"), o.optString("cal"), o.optString("calName"),
            o.optString("uid"), o.optLong("start"), o.optBoolean("allDay"), o.optBoolean("ring"), kind,
        )
    }
    return out
}

/** A reminder that fired late, for the health screen. */
data class LateFire(val title: String, val scheduledAt: Long, val firedAt: Long)

const val LATE_LOG_MAX = 20

fun encodeLate(list: List<LateFire>): String {
    val array = JSONArray()
    for (l in list.takeLast(LATE_LOG_MAX)) array.put(JSONObject().put("title", l.title).put("at", l.scheduledAt).put("fired", l.firedAt))
    return array.toString()
}

fun decodeLate(text: String): List<LateFire> {
    val array = try { JSONArray(text) } catch (e: org.json.JSONException) { return emptyList() }
    return (0 until array.length()).mapNotNull { i ->
        val o = array.optJSONObject(i) ?: return@mapNotNull null
        LateFire(o.optString("title"), o.optLong("at"), o.optLong("fired"))
    }
}
