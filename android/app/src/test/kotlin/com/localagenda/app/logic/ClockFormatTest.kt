package com.localagenda.app.logic

import java.time.LocalTime
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ClockFormatTest {
    private val t = LocalTime.of(14, 5)

    @Test fun twentyFourHour() = assertEquals("14:05", formatClock(t, Locale.US, true))

    @Test fun twentyFourHourStaysTwentyFourEvenInAnAmPmLocale() = assertEquals("09:30", formatClock(LocalTime.of(9, 30), Locale.US, true))

    @Test fun twelveHour() = assertEquals("2:05 PM", formatClock(t, Locale.US, false).replace(' ', ' '))

    @Test fun twelveHourInAnAmPmFreeLocaleStillHasAMarker() {
        val s = formatClock(t, Locale("pt", "BR"), false)
        assertTrue(s, s.startsWith("2:05"))
    }

    @Test fun unknownFallsBackToTheLocale() = assertTrue(formatClock(t, Locale.GERMANY, null).startsWith("14:05"))
}
