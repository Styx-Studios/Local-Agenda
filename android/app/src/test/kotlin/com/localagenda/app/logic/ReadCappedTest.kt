package com.localagenda.app.logic

import java.io.ByteArrayInputStream
import java.io.InputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class ReadCappedTest {
    /** Hands out at most 3 bytes per read, like a slow content provider. */
    private class Trickle(private val data: ByteArray) : InputStream() {
        private var at = 0
        override fun read(): Int = if (at < data.size) data[at++].toInt() and 0xFF else -1
        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (at >= data.size) return -1
            val n = minOf(len, 3, data.size - at)
            System.arraycopy(data, at, b, off, n)
            at += n
            return n
        }
    }

    @Test
    fun a_small_stream_is_read_whole() {
        val data = "BEGIN:VCALENDAR".toByteArray()
        assertArrayEquals(data, readCapped(Trickle(data), 100))
    }

    @Test
    fun a_stream_at_the_limit_is_read_whole() {
        val data = ByteArray(10) { it.toByte() }
        assertArrayEquals(data, readCapped(Trickle(data), 10))
    }

    @Test
    fun a_larger_stream_stops_one_byte_past_the_limit() {
        val data = ByteArray(200_000) { 1 }
        assertEquals(11, readCapped(Trickle(data), 10).size)
        assertEquals(100_001, readCapped(ByteArrayInputStream(data), 100_000).size)
    }
}
