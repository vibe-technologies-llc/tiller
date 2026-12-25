package tiller.phone.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints

@Composable
fun Frame(isStopBeside: Boolean, header: @Composable () -> Unit, page: @Composable () -> Unit) {
    val parts: @Composable () -> Unit = {
        Box { header() }
        Box(propagateMinConstraints = true) { page() }
    }

    Layout(parts, Modifier) { (head, body), room ->
        val above = head.measure(if (isStopBeside) room.copy(minWidth = 0, minHeight = 0) else acrossOf(room))
        val width = if (isStopBeside) room.maxWidth - above.width else room.maxWidth
        val height = if (isStopBeside) room.maxHeight else (room.maxHeight - above.height).coerceAtLeast(0)
        val below = body.measure(Constraints.fixed(width, height))

        layout(room.maxWidth, room.maxHeight) {
            below.placeRelative(0, room.maxHeight - height)
            above.placeRelative(room.maxWidth - above.width, 0)
        }
    }
}

private fun acrossOf(room: Constraints) = room.copy(minWidth = room.maxWidth, minHeight = 0)
