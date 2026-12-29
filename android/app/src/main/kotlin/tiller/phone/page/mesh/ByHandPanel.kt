package tiller.phone.page.mesh

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.part.ActionButton
import tiller.phone.part.LabeledRow
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.Quiet
import tiller.phone.printer.Presses
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownByHand
import uniffi.tiller_mobile.ShownHandButton

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ByHandPanel(byHand: ShownByHand, presses: Presses) {
    val paint = LocalPaint.current

    Panel(byHand.title, byHand.isOld) {
        byHand.sharedRefusal?.let { reason ->
            Quiet(reason, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
        }

        byHand.point?.let { point ->
            Text(
                point,
                Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                color = paint.accent,
                style = MaterialTheme.typography.titleSmall.merge(Figures),
            )
        }

        Surface(
            Modifier.fillMaxWidth(),
            shape = MaterialTheme.shapes.small,
            color = paint.ground,
            contentColor = paint.text,
            border = BorderStroke(1.dp, paint.border),
        ) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp), Arrangement.spacedBy(6.dp)) {
                LabeledRow(
                    leading = { Quiet(byHand.currentLabel) },
                    trailing = {
                        Text(
                            byHand.height,
                            Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                            style = MaterialTheme.typography.titleLarge.merge(Figures),
                        )
                    },
                )
                LabeledRow(
                    leading = { Quiet(byHand.belowLabel) },
                    trailing = { Text(byHand.lower, style = MaterialTheme.typography.bodyMedium.merge(Figures)) },
                )
                LabeledRow(
                    leading = { Quiet(byHand.aboveLabel) },
                    trailing = { Text(byHand.upper, style = MaterialTheme.typography.bodyMedium.merge(Figures)) },
                )
            }
        }

        Quiet(byHand.guide)

        StepGroup(byHand.lowerLabel, byHand.lowerSteps, presses)
        StepGroup(byHand.raiseLabel, byHand.raiseSteps, presses)
        StepGroup(byHand.halfwayLabel, listOf(byHand.bisectDown, byHand.bisectUp), presses)

        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(byHand.accept.button, presses, look = Look.PRIMARY, spoken = byHand.accept.spoken)
            ActionButton(byHand.abort.button, presses, spoken = byHand.abort.spoken)
        }

        Quiet(byHand.afterAccept)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StepGroup(label: String, buttons: List<ShownHandButton>, presses: Presses) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Quiet(label)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            buttons.forEach { hand ->
                key(hand.button.label) { ActionButton(hand.button, presses, spoken = hand.spoken) }
            }
        }
    }
}
