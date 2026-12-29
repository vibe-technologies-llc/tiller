package tiller.phone.page.file

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Presses
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterFileDeed
import uniffi.tiller_mobile.ShownChosen

@Composable
fun ChosenBar(
    chosen: ShownChosen,
    presses: Presses,
    onDownload: () -> Unit,
    onMove: () -> Unit,
    onDone: () -> Unit,
) {
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.padding(start = 16.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Quiet(chosen.words, Modifier.weight(1f))
            PressButton(stringResource(R.string.done), onDone, look = Look.BARE)
        }

        if (chosen.items.isNotEmpty()) {
            Row(
                Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                chosen.deeds.forEach { deed ->
                    val look = if (deed.deed == PrinterFileDeed.DELETE) Look.DANGER else Look.PLAIN

                    PressButton(
                        deed.label,
                        {
                            val action = deed.action

                            when {
                                action != null -> presses.press(action)
                                deed.refused != null -> Unit
                                deed.deed == PrinterFileDeed.DOWNLOAD -> onDownload()
                                deed.deed == PrinterFileDeed.MOVE -> onMove()
                            }
                        },
                        look = look,
                        refused = deed.refused,
                    )
                }
            }
        }

        chosen.deeds.mapNotNull { it.refused }.distinct().forEach {
            Quiet(it, Modifier.padding(horizontal = 16.dp))
        }
        HorizontalDivider(Modifier.padding(top = 4.dp), color = LocalPaint.current.border)
    }
}
