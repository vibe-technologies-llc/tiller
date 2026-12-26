package tiller.phone.shell

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp

private const val MOST_FOR_NOTICES = 0.45f
private val LEAST_FOR_THE_PAGE = 64.dp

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

@Composable
fun PageWithNotices(
    areNoticesAbove: Boolean,
    modifier: Modifier = Modifier,
    notices: @Composable () -> Unit,
    page: @Composable () -> Unit,
) {
    val parts: @Composable () -> Unit = {
        Box(propagateMinConstraints = true) { page() }
        Box { notices() }
    }

    Layout(parts, modifier) { (body, toast), room ->
        val share = (room.maxHeight * MOST_FOR_NOTICES).toInt().coerceAtLeast(0)
        val leavingThePage = (room.maxHeight - LEAST_FOR_THE_PAGE.roundToPx()).coerceAtLeast(0)
        val limit = if (areNoticesAbove) minOf(share, leavingThePage) else share
        val notice = toast.measure(room.copy(minWidth = 0, minHeight = 0, maxHeight = limit))
        val pageHeight = if (areNoticesAbove) (room.maxHeight - notice.height).coerceAtLeast(0) else room.maxHeight
        val below = body.measure(Constraints.fixed(room.maxWidth, pageHeight))

        layout(room.maxWidth, room.maxHeight) {
            if (areNoticesAbove) {
                notice.placeRelative((room.maxWidth - notice.width) / 2, 0)
                below.placeRelative(0, notice.height)
            } else {
                below.placeRelative(0, 0)
                notice.placeRelative((room.maxWidth - notice.width) / 2, room.maxHeight - notice.height)
            }
        }
    }
}

private fun acrossOf(room: Constraints) = room.copy(minWidth = room.maxWidth, minHeight = 0)
