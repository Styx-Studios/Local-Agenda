package com.localagenda.app.logic

import java.net.MalformedURLException
import java.net.URL

/** The refresh intervals a subscription offers, in minutes (6 hours is the default). */
val SUBSCRIPTION_INTERVALS = listOf(60u, 360u, 720u, 1440u)
const val DEFAULT_SUBSCRIPTION_MINUTES = 360u

/** Where a redirect from [current] to [location] goes, or `null` when it leaves https (or is not a link). */
fun httpsRedirect(current: String, location: String?): String? {
    if (location.isNullOrBlank()) return null
    val next = try { URL(URL(current), location) } catch (e: MalformedURLException) { return null }
    return next.toString().takeIf { next.protocol == "https" && !next.host.isNullOrEmpty() }
}

/**
 * Fetch and apply one subscription: [fetch] gives the text of the link, [apply] writes it, [failed] notes why it did
 * not work (the items then stay as they were). Returns the failure, or `null` when it worked.
 */
fun refreshSubscription(url: String, fetch: (String) -> String, apply: (String) -> Unit, failed: (String) -> Unit): String? {
    val why = try {
        apply(fetch(url))
        return null
    } catch (e: Exception) {
        if (e is kotlinx.coroutines.CancellationException) throw e
        e.message ?: e.javaClass.simpleName
    }
    failed(why)
    return why
}
