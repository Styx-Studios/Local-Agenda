package com.localagenda.app.work

import com.localagenda.app.ffi.maxIcsBytes
import com.localagenda.app.ffi.subscriptionUrl
import com.localagenda.app.logic.httpsRedirect
import com.localagenda.app.logic.readCapped
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import javax.net.ssl.HttpsURLConnection

/**
 * The network of a subscription the user created, and nothing else: download its `.ics`. https only (redirects too,
 * at most five), timeouts, the 8 MiB cap, no cookies, no user data, a generic User-Agent.
 */
object SubscriptionNet {
    private const val MAX_REDIRECTS = 5

    /** The text at [link] (`webcal://` read as `https://`); an [IOException] says why it failed. */
    fun fetch(link: String): String {
        val max = maxIcsBytes().toInt()
        var url = try { subscriptionUrl(link) } catch (e: com.localagenda.app.ffi.AgendaException) { throw IOException(e.message, e) }
        repeat(MAX_REDIRECTS + 1) {
            val parsed = URL(url)
            val conn = parsed.openConnection() as? HttpsURLConnection ?: throw IOException("only https links are fetched")
            try {
                conn.instanceFollowRedirects = false
                conn.connectTimeout = 15_000
                conn.readTimeout = 30_000
                conn.useCaches = false
                conn.setRequestProperty("Accept", "text/calendar, */*;q=0.5")
                conn.setRequestProperty("User-Agent", "LocalAgenda-Android")
                when (val code = conn.responseCode) {
                    HttpURLConnection.HTTP_OK -> {
                        if (conn.contentLengthLong > max) throw IOException("${parsed.host} sent a calendar larger than ${max / (1024 * 1024)} MiB")
                        val bytes = conn.inputStream.use { readCapped(it, max) }
                        if (bytes.size > max) throw IOException("${parsed.host} sent a calendar larger than ${max / (1024 * 1024)} MiB")
                        return String(bytes, Charsets.UTF_8)
                    }
                    301, 302, 303, 307, 308 -> {
                        url = httpsRedirect(url, conn.getHeaderField("Location")) ?: throw IOException("${parsed.host} redirected to a link that is not https")
                    }
                    else -> throw IOException("${parsed.host} answered HTTP $code")
                }
            } finally {
                conn.disconnect()
            }
        }
        throw IOException("too many redirects")
    }
}
