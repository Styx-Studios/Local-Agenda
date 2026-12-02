package com.localagenda.app.logic

import org.junit.Assert.assertEquals
import org.junit.Test

class RemindersTest {
    @Test
    fun partsPickTheBiggestExactUnit() {
        assertEquals(ReminderParts(Before.AT, 0, ReminderUnit.MINUTES), partsOf(0))
        assertEquals(ReminderParts(Before.BEFORE, 10, ReminderUnit.MINUTES), partsOf(10))
        assertEquals(ReminderParts(Before.BEFORE, 90, ReminderUnit.MINUTES), partsOf(90))
        assertEquals(ReminderParts(Before.BEFORE, 2, ReminderUnit.HOURS), partsOf(120))
        assertEquals(ReminderParts(Before.BEFORE, 1, ReminderUnit.DAYS), partsOf(1440))
        assertEquals(ReminderParts(Before.BEFORE, 2, ReminderUnit.WEEKS), partsOf(20160))
        assertEquals(ReminderParts(Before.AFTER, 15, ReminderUnit.MINUTES), partsOf(-15))
    }

    @Test
    fun minutesOfInvertsParts() {
        assertEquals(120, minutesOf(2, ReminderUnit.HOURS))
        assertEquals(10080, minutesOf(1, ReminderUnit.WEEKS))
        for (m in listOf(0, 5, 45, 60, 1440, 2880, 10080, 7)) {
            val p = partsOf(m)
            assertEquals(m, minutesOf(p.value, p.unit))
        }
    }

    @Test
    fun addingKeepsListSortedAndUnique() {
        assertEquals(listOf(5, 10, 60), withReminder(listOf(60, 10), 5))
        assertEquals(listOf(10, 60), withReminder(listOf(60, 10), 10))
        assertEquals(listOf(10), withoutReminder(listOf(60, 10), 60))
    }
}
