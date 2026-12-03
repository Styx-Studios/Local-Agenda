package com.localagenda.app.logic

import java.io.IOException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class SubscriptionLogicTest {
    @Test
    fun redirectsStayOnHttps() {
        assertEquals("https://cdn.example.org/h.ics", httpsRedirect("https://example.org/a.ics", "https://cdn.example.org/h.ics"))
        assertEquals("https://example.org/b/h.ics", httpsRedirect("https://example.org/a/x.ics", "/b/h.ics"))
        assertNull(httpsRedirect("https://example.org/a.ics", "http://example.org/a.ics"))
        assertNull(httpsRedirect("https://example.org/a.ics", "ftp://example.org/a.ics"))
        assertNull(httpsRedirect("https://example.org/a.ics", null))
        assertNull(httpsRedirect("https://example.org/a.ics", ""))
    }

    @Test
    fun aFailedFetchIsNotedAndNothingIsApplied() {
        var applied: String? = null
        var noted: String? = null
        val why = refreshSubscription("https://example.org/a.ics", fetch = { throw IOException("example.org answered HTTP 503") }, apply = { applied = it }, failed = { noted = it })
        assertEquals("example.org answered HTTP 503", why)
        assertEquals("example.org answered HTTP 503", noted)
        assertNull(applied)
    }

    @Test
    fun aGoodFetchIsApplied() {
        var applied: String? = null
        val why = refreshSubscription("https://example.org/a.ics", fetch = { "BEGIN:VCALENDAR" }, apply = { applied = it }, failed = { throw AssertionError("not a failure") })
        assertNull(why)
        assertEquals("BEGIN:VCALENDAR", applied)
    }

    @Test
    fun sixHoursIsTheDefaultInterval() {
        assertEquals(360u, DEFAULT_SUBSCRIPTION_MINUTES)
        assert(DEFAULT_SUBSCRIPTION_MINUTES in SUBSCRIPTION_INTERVALS)
    }
}
