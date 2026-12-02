package com.localagenda.app.update

import com.localagenda.app.logic.LATEST_RELEASE_API
import com.localagenda.app.logic.UpdateOffer
import com.localagenda.app.logic.checksumFor
import com.localagenda.app.logic.isAllowedDownload
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import javax.net.ssl.HttpsURLConnection

/** Why a check or an update failed (the UI says it in words). */
enum class UpdateFailure { NETWORK, HTTP, TOO_LARGE, DIGEST, STORAGE, INSTALL, NO_CHECKSUM }

class UpdateException(val failure: UpdateFailure, val code: Int = 0, cause: Throwable? = null) : IOException("update: $failure $code", cause)

/**
 * The only network the app has, and only when the user turned updates on: read the latest release of this
 * repository and download its APK. https only, no cookies, no user data, a generic User-Agent.
 */
object UpdateNet {
    private const val MAX_JSON_BYTES = 2L * 1024 * 1024
    const val MAX_APK_BYTES = 100L * 1024 * 1024
    private const val MAX_REDIRECTS = 5

    fun fetchLatestJson(): String = fetchText(LATEST_RELEASE_API, "application/vnd.github+json")

    fun fetchText(url: String, accept: String): String {
        val conn = open(url, accept)
        try {
            return String(conn.inputStream.use { readCapped(it) }, Charsets.UTF_8)
        } catch (e: IOException) {
            throw if (e is UpdateException) e else UpdateException(UpdateFailure.NETWORK, cause = e)
        } finally {
            conn.disconnect()
        }
    }

    /**
     * Download [offer]'s APK into [dest] and check it against the SHA-256 listed in the release's `SHA256SUMS.txt`.
     * A mismatch (or a missing line) deletes the file and fails; the APK is never handed to the installer unchecked.
     */
    fun download(offer: UpdateOffer, dest: File, onProgress: (Long, Long) -> Unit) {
        if (!isAllowedDownload(offer.apkUrl) || !isAllowedDownload(offer.sumsUrl)) throw UpdateException(UpdateFailure.NETWORK)
        if (offer.apkSize > MAX_APK_BYTES) throw UpdateException(UpdateFailure.TOO_LARGE)
        val expected = checksumFor(fetchText(offer.sumsUrl, "text/plain"), offer.apkUrl.substringAfterLast('/'))
            ?: throw UpdateException(UpdateFailure.NO_CHECKSUM)
        dest.parentFile?.mkdirs()
        val conn = open(offer.apkUrl, "application/octet-stream")
        val md = MessageDigest.getInstance("SHA-256")
        try {
            val total = conn.contentLengthLong.takeIf { it > 0 } ?: offer.apkSize
            if (total > MAX_APK_BYTES) throw UpdateException(UpdateFailure.TOO_LARGE)
            val out = try { dest.outputStream() } catch (e: IOException) { throw UpdateException(UpdateFailure.STORAGE, cause = e) }
            out.use { sink ->
                conn.inputStream.use { input ->
                    val buf = ByteArray(64 * 1024)
                    var read = 0L
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        read += n
                        if (read > MAX_APK_BYTES) throw UpdateException(UpdateFailure.TOO_LARGE)
                        md.update(buf, 0, n)
                        sink.write(buf, 0, n)
                        onProgress(read, total)
                    }
                    if (total > 0 && read != total) throw UpdateException(UpdateFailure.NETWORK)
                }
            }
            val actual = md.digest().joinToString("") { "%02x".format(it) }
            if (!MessageDigest.isEqual(actual.toByteArray(), expected.toByteArray())) throw UpdateException(UpdateFailure.DIGEST)
        } catch (e: IOException) {
            dest.delete()
            throw if (e is UpdateException) e else UpdateException(UpdateFailure.NETWORK, cause = e)
        } finally {
            conn.disconnect()
        }
    }

    /** Follows redirects by hand, https only (github.com sends the asset to its CDN). */
    private fun open(start: String, accept: String): HttpsURLConnection {
        var url = start
        repeat(MAX_REDIRECTS + 1) {
            val parsed = try { URL(url) } catch (e: IOException) { throw UpdateException(UpdateFailure.NETWORK, cause = e) }
            if (parsed.protocol != "https") throw UpdateException(UpdateFailure.NETWORK)
            val conn = parsed.openConnection() as? HttpsURLConnection ?: throw UpdateException(UpdateFailure.NETWORK)
            conn.instanceFollowRedirects = false
            conn.connectTimeout = 15_000
            conn.readTimeout = 30_000
            conn.useCaches = false
            conn.setRequestProperty("Accept", accept)
            conn.setRequestProperty("User-Agent", "LocalAgenda-Android")
            val code = try { conn.responseCode } catch (e: IOException) { conn.disconnect(); throw UpdateException(UpdateFailure.NETWORK, cause = e) }
            when (code) {
                HttpURLConnection.HTTP_OK -> return conn
                301, 302, 303, 307, 308 -> {
                    val location = conn.getHeaderField("Location")
                    conn.disconnect()
                    if (location.isNullOrEmpty()) throw UpdateException(UpdateFailure.HTTP, code)
                    url = URL(parsed, location).toString()
                }
                else -> { conn.disconnect(); throw UpdateException(UpdateFailure.HTTP, code) }
            }
        }
        throw UpdateException(UpdateFailure.NETWORK)
    }

    private fun readCapped(input: java.io.InputStream): ByteArray {
        val out = ByteArrayOutputStream()
        val buf = ByteArray(16 * 1024)
        var total = 0L
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            total += n
            if (total > MAX_JSON_BYTES) throw UpdateException(UpdateFailure.TOO_LARGE)
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }
}
