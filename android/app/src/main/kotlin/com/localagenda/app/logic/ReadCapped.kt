package com.localagenda.app.logic

import java.io.ByteArrayOutputStream
import java.io.InputStream

/**
 * Reads at most [limit] bytes of [input]; the result is longer than [limit] only by one byte, so the caller can tell
 * the stream was larger. `InputStream.readNBytes` does the same but exists only from Android 13 (API 33), and the app
 * runs from Android 8.
 */
fun readCapped(input: InputStream, limit: Int): ByteArray {
    val out = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    var left = limit + 1
    while (left > 0) {
        val n = input.read(buffer, 0, minOf(buffer.size, left))
        if (n < 0) break
        out.write(buffer, 0, n)
        left -= n
    }
    return out.toByteArray()
}
