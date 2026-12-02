package com.localagenda.app.logic

/** Where a block sits inside its day column, as fractions of the column width. */
data class Frame(val offset: Float, val width: Float)

const val CASCADE_STEP = 0.25f
const val CASCADE_MIN_WIDTH = 0.7f

/**
 * One or two overlapping events sit side by side; three or more cascade instead, each shifted right of the previous
 * one (about a quarter of the column, less when there are many) and never narrower than [CASCADE_MIN_WIDTH],
 * so titles stay readable. Draw in column order: the later column is on top.
 */
fun frameOf(p: Placed): Frame {
    if (p.cols <= 2) return Frame(p.col.toFloat() / p.cols, 1f / p.cols)
    val width = maxOf(CASCADE_MIN_WIDTH, 1f - CASCADE_STEP * (p.cols - 1))
    val step = minOf(CASCADE_STEP, (1f - width) / (p.cols - 1))
    return Frame(p.col * step, width)
}
