package com.localagenda.app.logic

import com.localagenda.app.ffi.OccurrenceRec
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/** An occurrence and the calendar (its key) it belongs to. */
data class Occ(val calendar: String, val rec: OccurrenceRec)

/** A timed stretch of one day, in minutes from midnight (0 to 1440). */
data class Seg(val startMin: Int, val endMin: Int)

/** Where [index] goes in a day column: column [col] of [cols] side by side. */
data class Placed(val index: Int, val col: Int, val cols: Int)

const val MIN_SEGMENT_MINUTES = 30

fun Occ.firstDay(zone: ZoneId): LocalDate =
    if (rec.allDay) LocalDate.parse(rec.start) else Instant.ofEpochMilli(rec.startMs).atZone(zone).toLocalDate()

/** The last day touched; an end exactly at midnight belongs to the day before (all-day ends are exclusive too). */
fun Occ.lastDay(zone: ZoneId): LocalDate {
    val first = firstDay(zone)
    val last = if (rec.allDay) {
        LocalDate.parse(rec.end).minusDays(1)
    } else if (rec.endMs > rec.startMs) {
        Instant.ofEpochMilli(rec.endMs - 1).atZone(zone).toLocalDate()
    } else {
        first
    }
    return if (last < first) first else last
}

/**
 * Occurrences by day, only for the days of [range] that have any; a multi-day event is in each
 * day it touches. Within a day: all-day first (by title), then by start.
 */
fun groupByDay(occs: List<Occ>, range: DateRange, zone: ZoneId): Map<LocalDate, List<Occ>> {
    val byDay = HashMap<LocalDate, MutableList<Occ>>()
    for (o in occs) {
        var day = maxOf(o.firstDay(zone), range.start)
        val last = minOf(o.lastDay(zone), range.endExclusive.minusDays(1))
        while (day <= last) {
            byDay.getOrPut(day) { mutableListOf() }.add(o)
            day = day.plusDays(1)
        }
    }
    val order = compareBy<Occ>({ !it.rec.allDay }, { if (it.rec.allDay) 0L else it.rec.startMs }, { it.rec.title.lowercase() })
    return byDay.toSortedMap().mapValues { (_, list) -> list.sortedWith(order) }
}

/** The part of a timed occurrence that falls on [day], at least [MIN_SEGMENT_MINUTES] tall. Null for all-day ones. */
fun segmentOn(o: Occ, day: LocalDate, zone: ZoneId): Seg? {
    if (o.rec.allDay) return null
    val start = Instant.ofEpochMilli(o.rec.startMs).atZone(zone)
    val end = Instant.ofEpochMilli(maxOf(o.rec.endMs, o.rec.startMs)).atZone(zone)
    val from = if (start.toLocalDate() == day) start.hour * 60 + start.minute else 0
    val to = if (end.toLocalDate() == day) end.hour * 60 + end.minute else 24 * 60
    return Seg(from, maxOf(to, minOf(from + MIN_SEGMENT_MINUTES, 24 * 60)))
}

/**
 * Side-by-side layout of overlapping segments: each cluster of segments that chain-overlap gets
 * its own number of columns; a segment takes the first column that is free when it starts.
 * The result is in the order of the input.
 */
fun layoutColumns(segs: List<Seg>): List<Placed> {
    val order = segs.indices.sortedWith(compareBy({ segs[it].startMin }, { -segs[it].endMin }))
    val col = IntArray(segs.size)
    val cols = IntArray(segs.size)
    var cluster = mutableListOf<Int>()
    var clusterEnd = -1
    var columnEnds = mutableListOf<Int>()

    fun close() {
        for (i in cluster) cols[i] = columnEnds.size
        cluster = mutableListOf()
        columnEnds = mutableListOf()
    }

    for (i in order) {
        val s = segs[i]
        if (cluster.isNotEmpty() && s.startMin >= clusterEnd) close()
        var c = columnEnds.indexOfFirst { it <= s.startMin }
        if (c < 0) {
            columnEnds.add(s.endMin)
            c = columnEnds.size - 1
        } else {
            columnEnds[c] = s.endMin
        }
        col[i] = c
        cluster.add(i)
        clusterEnd = if (cluster.size == 1) s.endMin else maxOf(clusterEnd, s.endMin)
    }
    close()
    return segs.indices.map { Placed(it, col[it], cols[it]) }
}
