package tiller.phone.theme

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.core.graphics.toColorInt
import uniffi.tiller_mobile.PrinterViewerColours
import uniffi.tiller_mobile.ShownPalette
import uniffi.tiller_mobile.ShownTone

class Paint(palette: ShownPalette) {
    private val tokens = palette.tokens.associate { it.name to Color(it.colour.toColorInt()) }

    private val named = palette.tokens.associate { it.name to it.colour }

    val viewerColours =
        PrinterViewerColours(
            panel = named.getValue("panel"),
            border = named.getValue("border"),
            muted = named.getValue("muted"),
            text = named.getValue("text"),
        )

    val isDark = palette.isDark
    val ground = token("ground")
    val panel = token("panel")
    val raised = token("raised")
    val hover = token("hover")
    val border = token("border")
    val text = token("text")
    val muted = token("muted")
    val accent = token("accent")
    val accentInk = token("accent-ink")
    val good = token("good")
    val warning = token("warning")
    val danger = token("danger")
    val heat = token("heat")
    val lines = palette.lines.map { Color(it.toColorInt()) }
    val heights = palette.heights.map { Color(it.toColorInt()) }
    val heightInk = Color(palette.heightInk.toColorInt())

    fun of(tone: ShownTone) =
        when (tone) {
            ShownTone.QUIET -> muted
            ShownTone.GOOD -> good
            ShownTone.WARNING -> warning
            ShownTone.DANGER -> danger
        }

    private fun token(name: String) = tokens.getValue(name)
}

val LocalPaint = staticCompositionLocalOf<Paint> { error("no theme around") }
