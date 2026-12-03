package com.localagenda.app.logic

/**
 * A horizontal drag on the calendar views steps the range, except one that starts in the strip at
 * the start edge: that one is left to the drawer, as on the Tasks page. [startX] is measured from
 * the start edge, so the same strip works in right-to-left layouts.
 */
fun leavesToDrawer(startX: Float, edgePx: Float): Boolean = startX < edgePx

/** The range step of a finished drag of [dx] pixels: -1 back, 1 forward, 0 too short. */
fun swipeStep(dx: Float, thresholdPx: Float): Int = when {
    dx > thresholdPx -> -1
    dx < -thresholdPx -> 1
    else -> 0
}

/** The "ring as alarm" calendars after the switch of [key] is set to [on]. */
fun withRing(ring: Set<String>, key: String, on: Boolean): Set<String> = if (on) ring + key else ring - key
