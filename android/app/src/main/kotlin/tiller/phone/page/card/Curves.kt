package tiller.phone.page.card

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import tiller.phone.theme.Paint
import uniffi.tiller_mobile.CurvePoint
import uniffi.tiller_mobile.ShownCurve
import uniffi.tiller_mobile.ShownCurves
import uniffi.tiller_mobile.ShownMark

private const val SECONDS_SHOWN = 600u
private val ROOM_FOR_LEVELS = 36.dp
private val ROOM_FOR_MOMENTS = 18.dp
private val BETWEEN_MOMENTS = 12.dp

@Composable
fun Curves(line: Line) {
    val paint = LocalPaint.current
    val measurer = rememberTextMeasurer()
    val density = LocalDensity.current
    var size by remember { mutableStateOf(IntSize.Zero) }

    val scale = density.fontScale.coerceAtLeast(1f)
    val left = with(density) { (ROOM_FOR_LEVELS * scale).toPx() }
    val below = with(density) { (ROOM_FOR_MOMENTS * scale).toPx() }
    val width = size.width - left
    val height = size.height - below
    val curves =
        remember(line, line.showing.curvesDrawnAnew, size) {
            if (width > 0 && height > 0) {
                line.printer.temperatureCurves(width.toDouble(), height.toDouble(), SECONDS_SHOWN)
            } else {
                null
            }
        }

    LaunchedEffect(line) { line.ask(line.printer::readTemperatureCurves) }

    Canvas(
        Modifier.fillMaxWidth().height(160.dp).onSizeChanged { size = it }.semantics {
            contentDescription = curves?.spoken.orEmpty()
        }
    ) {
        if (curves != null) {
            drawMarks(curves, measurer, paint, left, height)
            inset(left, 0f, 0f, below) { drawLines(curves, paint) }
        }
    }

    curves?.let { Names(it.lines, paint) }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Names(lines: List<ShownCurve>, paint: Paint) {
    FlowRow(Modifier.clearAndSetSemantics {}, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        lines.forEach { line ->
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(12.dp, 3.dp).background(paint.of(line)))
                Text(line.name, color = paint.muted, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

private fun Paint.of(line: ShownCurve): Color = lines[line.colour.toInt() % lines.size]

private fun DrawScope.drawMarks(
    curves: ShownCurves,
    measurer: TextMeasurer,
    paint: Paint,
    left: Float,
    height: Float,
) {
    val style = TextStyle(color = paint.muted, fontSize = 10.sp).merge(Figures)

    var above = 0f

    curves.levels.sortedBy(ShownMark::at).forEach { level ->
        val down = level.at.toFloat()
        val words = measurer.measure(level.label, style)
        val top = (down - words.size.height / 2).coerceIn(0f, height)

        drawLine(paint.border, Offset(left, down), Offset(size.width, down))

        if (top >= above) {
            drawText(words, topLeft = Offset(0f, top))
            above = top + words.size.height
        }
    }

    var free = size.width

    curves.moments.sortedByDescending(ShownMark::at).forEach { moment ->
        val words = measurer.measure(moment.label, style)
        val across = (left + moment.at.toFloat() - words.size.width / 2).coerceAtMost(size.width - words.size.width)

        if (across >= left && across + words.size.width <= free) {
            drawText(words, topLeft = Offset(across, height))
            free = across - BETWEEN_MOMENTS.toPx()
        }
    }
}

private fun DrawScope.drawLines(curves: ShownCurves, paint: Paint) {
    val dashes = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx()))

    curves.lines.forEach { line ->
        val ink = paint.of(line)

        line.targets.forEach { stroke(it, ink, Stroke(1.dp.toPx(), pathEffect = dashes)) }
        line.readings.forEach { stroke(it, ink, Stroke(2.dp.toPx(), cap = StrokeCap.Round)) }
    }
}

private fun DrawScope.stroke(points: List<CurvePoint>, ink: Color, stroke: Stroke) {
    val path = Path()

    points.forEachIndexed { index, point ->
        val (across, down) = point.across.toFloat() to point.down.toFloat()

        if (index == 0) path.moveTo(across, down) else path.lineTo(across, down)
    }
    drawPath(path, ink, style = stroke)
}
