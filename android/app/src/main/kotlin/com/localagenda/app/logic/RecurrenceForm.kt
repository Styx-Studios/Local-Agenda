package com.localagenda.app.logic

import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter

enum class Freq { NONE, DAILY, WEEKLY, MONTHLY, YEARLY }

enum class EndKind { NEVER, UNTIL, COUNT }

/** The simple recurrence the editor offers: a frequency and optionally an end. */
data class RecurrenceForm(
    val freq: Freq = Freq.NONE,
    val end: EndKind = EndKind.NEVER,
    val until: LocalDate? = null,
    val count: Int? = null,
)

sealed interface ParsedRule {
    /** A rule the form can express exactly. */
    data class Simple(val form: RecurrenceForm) : ParsedRule

    /** Anything else (BYDAY, INTERVAL > 1, ...): kept as it is, shown read-only. */
    data class Custom(val raw: String) : ParsedRule
}

private val DATE = DateTimeFormatter.ofPattern("yyyyMMdd")
private val UTC_STAMP = DateTimeFormatter.ofPattern("yyyyMMdd'T'HHmmss'Z'")

/** Read an `RRULE` value. A UTC `UNTIL` becomes the local date in [zone]. */
fun parseRule(rrule: String?, zone: ZoneId): ParsedRule {
    val text = rrule?.trim().orEmpty().removePrefix("RRULE:").removePrefix("rrule:").trim()
    if (text.isEmpty()) return ParsedRule.Simple(RecurrenceForm())
    val custom = ParsedRule.Custom(rrule?.trim().orEmpty())
    val parts = LinkedHashMap<String, String>()
    for (piece in text.split(';')) {
        val (k, v) = piece.split('=', limit = 2).takeIf { it.size == 2 } ?: return custom
        if (parts.put(k.trim().uppercase(), v.trim().uppercase()) != null) return custom
    }
    if (!parts.keys.all { it in setOf("FREQ", "COUNT", "UNTIL", "INTERVAL") }) return custom
    if ("COUNT" in parts && "UNTIL" in parts) return custom
    if (parts["INTERVAL"]?.let { it != "1" } == true) return custom
    val freq = when (parts["FREQ"]) {
        "DAILY" -> Freq.DAILY
        "WEEKLY" -> Freq.WEEKLY
        "MONTHLY" -> Freq.MONTHLY
        "YEARLY" -> Freq.YEARLY
        else -> return custom
    }
    parts["COUNT"]?.let { c ->
        val n = c.toIntOrNull()?.takeIf { it > 0 } ?: return custom
        return ParsedRule.Simple(RecurrenceForm(freq, EndKind.COUNT, count = n))
    }
    parts["UNTIL"]?.let { u ->
        val day = untilDate(u, zone) ?: return custom
        return ParsedRule.Simple(RecurrenceForm(freq, EndKind.UNTIL, until = day))
    }
    return ParsedRule.Simple(RecurrenceForm(freq))
}

private fun untilDate(raw: String, zone: ZoneId): LocalDate? = runCatching {
    when {
        raw.length == 8 -> LocalDate.parse(raw, DATE)
        raw.endsWith("Z") -> java.time.LocalDateTime.parse(raw, UTC_STAMP).atOffset(ZoneOffset.UTC).atZoneSameInstant(zone).toLocalDate()
        else -> LocalDate.parse(raw.take(8), DATE)
    }
}.getOrNull()

/** The `RRULE` value for a form (`null` for none). An end that is not filled in counts as "never". */
fun buildRule(form: RecurrenceForm, allDay: Boolean, zone: ZoneId): String? {
    val freq = when (form.freq) {
        Freq.NONE -> return null
        Freq.DAILY -> "DAILY"
        Freq.WEEKLY -> "WEEKLY"
        Freq.MONTHLY -> "MONTHLY"
        Freq.YEARLY -> "YEARLY"
    }
    val base = "FREQ=$freq"
    return when (form.end) {
        EndKind.NEVER -> base
        EndKind.COUNT -> form.count?.takeIf { it > 0 }?.let { "$base;COUNT=$it" } ?: base
        EndKind.UNTIL -> form.until?.let { day ->
            if (allDay) {
                "$base;UNTIL=${day.format(DATE)}"
            } else {
                // RFC 5545: a timed event's UNTIL is a UTC instant. The last second of the local day.
                val instant = day.atTime(LocalTime.of(23, 59, 59)).atZone(zone).withZoneSameInstant(ZoneOffset.UTC)
                "$base;UNTIL=${instant.format(UTC_STAMP)}"
            }
        } ?: base
    }
}
