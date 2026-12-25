package tiller.phone.page.file

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Look
import tiller.phone.part.PictureOfPrint
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.shell.LocalGoTo
import tiller.phone.shell.PageHere
import tiller.phone.shell.Sheet
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterFileDeed
import uniffi.tiller_mobile.PrinterFileWork
import uniffi.tiller_mobile.ShownFile
import uniffi.tiller_mobile.ShownFileDeed

private val HERE =
    setOf(
        PrinterFileDeed.PRINT,
        PrinterFileDeed.ENQUEUE,
        PrinterFileDeed.DOWNLOAD,
        PrinterFileDeed.VIEW,
        PrinterFileDeed.RENAME,
        PrinterFileDeed.MOVE,
        PrinterFileDeed.DELETE,
    )

@Composable
fun FileSheet(file: ShownFile, line: Line, onDownload: () -> Unit, onMove: () -> Unit, onDone: () -> Unit) {
    var isRenaming by rememberSaveable { mutableStateOf(false) }
    val goTo = LocalGoTo.current

    if (isRenaming) {
        NameSheet(file.name, stringResource(R.string.rename), file.name, onDone) {
            line.presses.press(PrinterAction.Files(PrinterFileWork.Rename(file.path, it)))
        }
        return
    }

    Sheet(file.name, onDone) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            PictureOfPrint(file.picture, line.pictures, 72.dp, file.isFolder)
            Quiet(file.facts, Modifier.weight(1f))
        }

        file.deeds.filter { it.deed in HERE }.forEach { deed ->
            DeedButton(deed) {
                val action = deed.action

                when {
                    deed.refused != null && action == null -> Unit
                    deed.deed == PrinterFileDeed.RENAME -> isRenaming = true
                    deed.deed == PrinterFileDeed.DOWNLOAD -> {
                        onDownload()
                        onDone()
                    }
                    deed.deed == PrinterFileDeed.MOVE -> {
                        onDone()
                        onMove()
                    }
                    deed.deed == PrinterFileDeed.VIEW -> {
                        line.viewToolpaths(file.path)
                        onDone()
                        goTo(PageHere.VIEWER)
                    }
                    action != null -> {
                        line.presses.press(action)
                        onDone()
                    }
                }
            }
        }
    }
}

@Composable
private fun DeedButton(deed: ShownFileDeed, onPress: () -> Unit) {
    val look =
        when (deed.deed) {
            PrinterFileDeed.PRINT -> Look.PRIMARY
            PrinterFileDeed.DELETE -> Look.DANGER
            else -> Look.PLAIN
        }

    PressButton(deed.label, onPress, Modifier.fillMaxWidth(), look, refused = deed.refused)
    deed.refused?.let { Quiet(it) }
}
