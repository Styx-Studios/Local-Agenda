package com.localagenda.app.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GesturesTest {
    @Test
    fun aDragFromTheStartEdgeIsLeftToTheDrawer() {
        assertTrue(leavesToDrawer(startX = 10f, edgePx = 96f))
        assertFalse(leavesToDrawer(startX = 300f, edgePx = 96f))
    }

    @Test
    fun aLongEnoughDragStepsTheRange() {
        assertEquals(-1, swipeStep(200f, 160f))
        assertEquals(1, swipeStep(-200f, 160f))
        assertEquals(0, swipeStep(100f, 160f))
    }

    @Test
    fun theRingSwitchAddsAndRemovesOnlyItsCalendar() {
        assertEquals(setOf("a", "b"), withRing(setOf("a"), "b", true))
        assertEquals(setOf("a"), withRing(setOf("a", "b"), "b", false))
        assertEquals(setOf("a"), withRing(setOf("a"), "a", true))
    }
}
