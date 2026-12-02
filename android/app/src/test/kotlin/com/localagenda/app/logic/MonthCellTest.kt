package com.localagenda.app.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class MonthCellTest {
    @Test fun emptyDayShowsNothing() = assertEquals(MonthCell(0, 0), monthCell(0, 3))

    @Test fun fitsWithoutOverflow() {
        assertEquals(MonthCell(2, 0), monthCell(2, 3))
        assertEquals(MonthCell(3, 0), monthCell(3, 3))
    }

    @Test fun overflowTakesTheLastLine() {
        assertEquals(MonthCell(2, 2), monthCell(4, 3))
        assertEquals(MonthCell(2, 8), monthCell(10, 3))
    }

    @Test fun tinyCellsOnlyShowTheCount() {
        assertEquals(MonthCell(0, 2), monthCell(2, 1))
        assertEquals(MonthCell(0, 5), monthCell(5, 0))
    }
}
