package com.localagenda.app.logic

import java.time.ZoneId
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

/** One line of the home-screen widget: an occurrence of today or tomorrow, ready to draw. */
data class NextRow(val startMs: Long, val allDay: Boolean, val title: String, val color: String, val calendar: String, val uid: String, val tomorrow: Boolean)

const val NEXT_ROWS_MAX = 8

/**
 * The widget's rows: occurrences of today and tomorrow (in [zone]) that have not ended at [now], all-day first within
 * a day, then by start; at most [max]. [colorOf] gives a calendar's `#RRGGBB`.
 */
fun nextRows(occs: List<Occ>, colorOf: (String) -> String, now: Long, zone: ZoneId, max: Int = NEXT_ROWS_MAX): List<NextRow> {
    val today = java.time.Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
    val range = DateRange(today, today.plusDays(2))
    val byDay = groupByDay(occs, range, zone)
    val out = ArrayList<NextRow>()
    for ((day, list) in byDay) {
        for (o in list) {
            val ended = !o.rec.allDay && day == today && (if (o.rec.endMs > o.rec.startMs) o.rec.endMs else o.rec.startMs) < now
            if (ended) continue
            out += NextRow(o.rec.startMs, o.rec.allDay, o.rec.title, colorOf(o.calendar), o.calendar, o.rec.uid, day != today)
        }
    }
    return out.take(max)
}

fun encodeRows(rows: List<NextRow>): String {
    val a = JSONArray()
    for (r in rows) a.put(JSONObject().put("s", r.startMs).put("d", r.allDay).put("t", r.title).put("c", r.color).put("k", r.calendar).put("u", r.uid).put("n", r.tomorrow))
    return a.toString()
}

fun decodeRows(text: String): List<NextRow> {
    val a = try { JSONArray(text) } catch (e: JSONException) { return emptyList() }
    return (0 until a.length()).mapNotNull { i ->
        val o = a.optJSONObject(i) ?: return@mapNotNull null
        NextRow(o.optLong("s"), o.optBoolean("d"), o.optString("t"), o.optString("c"), o.optString("k"), o.optString("u"), o.optBoolean("n"))
    }
}
