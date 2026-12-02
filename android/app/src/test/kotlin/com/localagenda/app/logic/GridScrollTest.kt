package com.localagenda.app.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class GridScrollTest {
    @Test fun nothingToAnchorUsesTheDefault() = assertEquals(DEFAULT_GRID_HOUR, initialGridHour(null, null))

    @Test fun anHourBeforeTheFirstEvent() = assertEquals(8, initialGridHour(9 * 60 + 30, null))

    @Test fun nowWinsWhenEarlierThanTheFirstEvent() = assertEquals(4, initialGridHour(14 * 60, 5 * 60 + 10))

    @Test fun theFirstEventWinsWhenEarlierThanNow() = assertEquals(8, initialGridHour(9 * 60, 15 * 60))

    @Test fun neverBeforeMidnightNorTooLate() {
        assertEquals(0, initialGridHour(20, null))
        assertEquals(17, initialGridHour(23 * 60, null))
    }
}
