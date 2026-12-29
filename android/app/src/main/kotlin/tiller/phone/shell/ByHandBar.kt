package tiller.phone.shell

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.part.LabeledRow
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownByHand

private const val OLD = 0.72f

fun showsByHandBar(isActive: Boolean, isAtThePrinters: Boolean, isAskingToSignIn: Boolean, page: PageHere) =
    isActive && !isAtThePrinters && !isAskingToSignIn && page != PageHere.BED_MESH

@Composable
fun ByHandBar(byHand: ShownByHand, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val paint = LocalPaint.current

    Surface(
        modifier
            .fillMaxWidth()
            .padding(start = 12.dp, top = 8.dp, end = 12.dp, bottom = 4.dp)
            .alpha(if (byHand.isOld) OLD else 1f),
        shape = MaterialTheme.shapes.medium,
        color = paint.panel,
        contentColor = paint.text,
        border = BorderStroke(1.dp, paint.accent),
    ) {
        LabeledRow(
            leading = {
                Text(
                    byHand.barSummary,
                    Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    style = MaterialTheme.typography.titleSmall.merge(Figures),
                )
            },
            trailing = { Text(byHand.barOpen, style = MaterialTheme.typography.titleSmall, color = paint.accent) },
            modifier =
                Modifier.fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clickable(role = Role.Button, onClick = onOpen)
                    .padding(horizontal = 14.dp, vertical = 10.dp),
        )
    }
}
