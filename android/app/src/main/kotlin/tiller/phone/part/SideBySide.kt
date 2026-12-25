package tiller.phone.part

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp

@Composable
fun SideBySide(inTheFirst: Int?, gap: Dp, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Layout(content, modifier) { parts, room ->
        val between = gap.roundToPx()
        val split = inTheFirst?.takeIf { it in 1..<parts.size } ?: parts.size
        val width = if (split < parts.size) (room.maxWidth - between) / 2 else room.maxWidth
        val shown = parts.map { it.measure(Constraints.fixedWidth(width)) }
        val columns = listOf(shown.take(split), shown.drop(split)).map { it.filter { part -> part.height > 0 } }

        layout(room.maxWidth, columns.maxOf { heightOf(it, between) }) {
            columns.forEachIndexed { index, column ->
                var down = 0

                column.forEach { part ->
                    part.placeRelative(index * (width + between), down)
                    down += part.height + between
                }
            }
        }
    }
}

private fun heightOf(column: List<Placeable>, between: Int) =
    column.sumOf(Placeable::height) + between * (column.size - 1).coerceAtLeast(0)
