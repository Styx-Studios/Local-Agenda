package com.localagenda.app.logic

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CascadeTest {
    @Test fun aloneFillsTheColumn() = assertEquals(Frame(0f, 1f), frameOf(Placed(0, 0, 1)))

    @Test fun twoStaySideBySide() {
        assertEquals(Frame(0.5f, 0.5f), frameOf(Placed(1, 1, 2)))
    }

    @Test fun threeCascadeWithAReadableWidth() {
        val f = (0..2).map { frameOf(Placed(it, it, 3)) }
        assertTrue(f.all { it.width >= CASCADE_MIN_WIDTH })
        assertTrue(f[0].offset < f[1].offset && f[1].offset < f[2].offset)
        assertTrue(f.all { it.offset + it.width <= 1.0001f })
    }

    @Test fun manyNeverGetNarrowerThanTheMinimumAndStayInside() {
        for (n in 3..8) for (c in 0 until n) {
            val f = frameOf(Placed(c, c, n))
            assertTrue(f.width >= CASCADE_MIN_WIDTH)
            assertTrue("n=$n c=$c", f.offset + f.width <= 1.0001f)
        }
    }
}
