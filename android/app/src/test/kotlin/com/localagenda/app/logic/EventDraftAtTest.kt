package com.localagenda.app.logic

import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Test

class EventDraftAtTest {
    private val day = LocalDate.of(2026, 12, 2)
    private val zone = ZoneId.of("America/Cuiaba")

    @Test fun snapsToTheNearestQuarter() {
        assertEquals(LocalTime.of(9, 0), snapToQuarter(LocalTime.of(9, 7)))
        assertEquals(LocalTime.of(9, 15), snapToQuarter(LocalTime.of(9, 8)))
        assertEquals(LocalTime.of(10, 0), snapToQuarter(LocalTime.of(9, 53)))
    }

    @Test fun neverRollsOverMidnight() = assertEquals(LocalTime.of(23, 45), snapToQuarter(LocalTime.of(23, 58)))

    @Test fun longPressDraftStartsWhereYouPressedAndLastsAnHour() {
        val d = EventDraft.at(day, LocalTime.of(14, 20), "cal", zone)
        assertEquals(day, d.startDate)
        assertEquals(LocalTime.of(14, 15), d.startTime)
        assertEquals(LocalTime.of(15, 15), d.endTime)
        assertEquals("cal", d.calendar)
    }
}
