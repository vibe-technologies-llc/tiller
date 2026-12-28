package tiller.phone.page.card

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.CollectionInfo
import androidx.compose.ui.semantics.CollectionItemInfo
import androidx.compose.ui.semantics.collapse
import androidx.compose.ui.semantics.collectionInfo
import androidx.compose.ui.semantics.collectionItemInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.expand
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.Glyph
import tiller.phone.part.Look
import tiller.phone.part.Quiet
import tiller.phone.printer.Presses
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownPart
import uniffi.tiller_mobile.ShownParts

@Composable
fun PrintParts(parts: ShownParts, presses: Presses) {
    val paint = LocalPaint.current
    var isOpen by rememberSaveable { mutableStateOf(false) }
    val summaryFocus = remember { FocusRequester() }
    var previousWithButtons by remember { mutableStateOf(emptySet<String>()) }
    val withButtons = remember(parts.rows) { partsWithButtons(parts.rows) }

    LaunchedEffect(isOpen, withButtons) {
        val shouldFocus = isOpen && aPartWasLeftOut(previousWithButtons, parts.rows)

        previousWithButtons = if (isOpen) withButtons else emptySet()
        if (shouldFocus) {
            summaryFocus.requestFocus()
        }
    }

    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        Button(
            onClick = { isOpen = !isOpen },
            modifier =
                Modifier.heightIn(min = 48.dp).widthIn(min = 48.dp).focusRequester(summaryFocus).semantics {
                    if (isOpen) {
                        collapse {
                            isOpen = false
                            true
                        }
                    } else {
                        expand {
                            isOpen = true
                            true
                        }
                    }
                },
            shape = MaterialTheme.shapes.small,
            colors = ButtonDefaults.buttonColors(containerColor = Color.Transparent, contentColor = paint.accent),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(parts.summary)
                Glyph(if (isOpen) R.drawable.icon_up else R.drawable.icon_down, size = 18.dp)
            }
        }

        if (isOpen) {
            Column(
                Modifier.fillMaxWidth().semantics {
                    contentDescription = parts.heading
                    collectionInfo = CollectionInfo(rowCount = parts.rows.size, columnCount = 1)
                },
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                parts.rows.forEachIndexed { index, row ->
                    key(row.name) { PartRow(row, index, presses) }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PartRow(row: ShownPart, index: Int, presses: Presses) {
    val paint = LocalPaint.current

    Surface(
        Modifier.fillMaxWidth().semantics {
            collectionItemInfo = CollectionItemInfo(rowIndex = index, rowSpan = 1, columnIndex = 0, columnSpan = 1)
        },
        shape = MaterialTheme.shapes.small,
        color = if (row.isCurrent) paint.raised else Color.Transparent,
        border = if (row.isCurrent) BorderStroke(1.dp, paint.border) else null,
    ) {
        FlowRow(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
            itemVerticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f).widthIn(min = 140.dp), Arrangement.spacedBy(2.dp)) {
                Text(
                    row.name,
                    color = if (row.isLeftOut) paint.muted else paint.text,
                    fontWeight = if (row.isCurrent) FontWeight.SemiBold else FontWeight.Normal,
                    textDecoration = if (row.isLeftOut) TextDecoration.LineThrough else TextDecoration.None,
                    style = MaterialTheme.typography.bodyLarge,
                )
                row.state?.let { Quiet(it) }
            }

            if (!row.isLeftOut) {
                ActionButton(row.leaveOut, presses, look = Look.BARE, spoken = row.spoken)
            }
        }
    }
}

internal fun partsWithButtons(rows: List<ShownPart>): Set<String> =
    rows.filterNot(ShownPart::isLeftOut).mapTo(mutableSetOf(), ShownPart::name)

internal fun aPartWasLeftOut(previousWithButtons: Set<String>, rows: List<ShownPart>): Boolean =
    previousWithButtons.any { name -> rows.any { it.name == name && it.isLeftOut } }
