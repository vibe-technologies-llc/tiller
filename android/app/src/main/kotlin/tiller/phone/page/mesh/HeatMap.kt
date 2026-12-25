package tiller.phone.page.mesh

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tiller.phone.R
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownMesh

private val GAP = 2.dp
private val CORNER = 3.dp
private val ROOM_BESIDE = 6.dp
private val MARK = 11.sp

@Composable
fun HeatMap(mesh: ShownMesh, tallest: Dp) {
    val paint = LocalPaint.current
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    val mark = remember(paint) { Figures.copy(fontSize = MARK, color = paint.muted) }
    val ink = remember(paint) { Figures.copy(fontSize = MARK, color = paint.heightInk) }
    val spoken =
        mesh.flatness?.let { (listOf(it.headline) + it.findings).joinToString(" ") }
            ?: stringResource(R.string.heights_of_the_bed)

    val names = remember(mesh.rows, mark, density) { mesh.rows.map { measurer.measure(it.name, mark) } }

    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val room =
            with(density) {
                val beside = (names.maxOfOrNull { it.size.width } ?: 0) + ROOM_BESIDE.toPx()
                val under = measurer.measure("0", mark).size.height + GAP.toPx()

                MeshRoom(constraints.maxWidth.toFloat(), beside, under, mesh.columns.size, mesh.rows.size, tallest.toPx())
            }

        Canvas(
            Modifier.fillMaxWidth().height(with(density) { room.height.toDp() }).semantics {
                contentDescription = spoken
            },
        ) {
            val gap = GAP.toPx()
            var freeBelow = Float.NEGATIVE_INFINITY

            mesh.rows.forEachIndexed { down, row ->
                val name = names[down]
                val top = down * room.cellHeight + (room.cellHeight - name.size.height) / 2

                if (top >= freeBelow) {
                    drawText(name, topLeft = Offset(room.beside - ROOM_BESIDE.toPx() - name.size.width, top))
                    freeBelow = top + name.size.height
                }

                row.shades.forEachIndexed { across, shade ->
                    val colour = shade?.let { paint.heights.getOrNull(it.toInt()) } ?: return@forEachIndexed
                    val corner = Offset(room.left(across), down * room.cellHeight)
                    val size = Size(room.cellWidth - gap, room.cellHeight - gap)

                    drawRoundRect(colour, corner, size, CornerRadius(CORNER.toPx()))
                    writeInside(measurer, row.heights[across], ink, corner, size)
                }
            }

            drawColumnNames(measurer, mesh.columns, mark, room)
        }
    }
}

private fun DrawScope.writeInside(measurer: TextMeasurer, words: String, style: TextStyle, corner: Offset, size: Size) {
    val number = measurer.measure(words, style)

    if (number.size.width < size.width - GAP.toPx() && number.size.height < size.height) {
        val centred = Offset((size.width - number.size.width) / 2, (size.height - number.size.height) / 2)

        drawText(number, topLeft = corner + centred)
    }
}

private fun DrawScope.drawColumnNames(measurer: TextMeasurer, columns: List<String>, style: TextStyle, room: MeshRoom) {
    var free = Float.NEGATIVE_INFINITY

    columns.forEachIndexed { across, name ->
        val words = measurer.measure(name, style)
        val left = room.left(across) + (room.cellWidth - words.size.width) / 2

        if (left >= free) {
            drawText(words, topLeft = Offset(left, room.height - room.under + GAP.toPx()))
            free = left + words.size.width + ROOM_BESIDE.toPx()
        }
    }
}
