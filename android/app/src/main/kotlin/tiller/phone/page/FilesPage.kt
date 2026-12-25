package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.HorizontalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.activity.compose.BackHandler
import tiller.phone.R
import tiller.phone.page.file.FileRow
import tiller.phone.page.file.FileSheet
import tiller.phone.page.file.NameSheet
import tiller.phone.part.Empty
import tiller.phone.part.Field
import tiller.phone.part.GlyphButton
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterFileWork
import uniffi.tiller_mobile.ShownBlank
import uniffi.tiller_mobile.ShownFiles
import uniffi.tiller_mobile.ShownFolder

private const val G_CODES = "gcodes"
private const val ROWS_BEFORE_MORE = 10

@Composable
fun FilesPage(line: Line) {
    var folder by rememberSaveable { mutableStateOf(G_CODES) }
    var search by rememberSaveable { mutableStateOf("") }
    var openFile by rememberSaveable { mutableStateOf<String?>(null) }
    var isNamingAFolder by rememberSaveable { mutableStateOf(false) }

    val files = line.showing.files
    val open = { path: String ->
        search = ""
        folder = path
    }

    LaunchedEffect(line, folder) { look(line, folder, search) }

    BackHandler(folder != G_CODES) {
        files?.way?.dropLast(1)?.lastOrNull()?.let { open(it.path) } ?: open(G_CODES)
    }

    Column(Modifier.fillMaxSize()) {
        Row(Modifier.padding(start = 16.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Field(
                stringResource(R.string.search),
                search,
                {
                    search = it
                    line.ask { line.printer.searchFiles(it) }
                },
                Modifier.weight(1f),
            )

            if (files?.canBeChanged == true) {
                GlyphButton(
                    R.drawable.icon_new_folder,
                    stringResource(R.string.new_folder),
                    { isNamingAFolder = true },
                    Modifier.padding(top = 8.dp),
                )
            }
        }

        if (files != null) {
            WayHere(files, open)
            Rows(files, line, { line.ask(line.printer::readFilesAgain) }, open) { openFile = it }
        }
    }

    files?.rows?.find { it.path == openFile }?.let { file -> FileSheet(file, line) { openFile = null } }

    if (isNamingAFolder) {
        NameSheet(stringResource(R.string.new_folder), stringResource(R.string.create), "", { isNamingAFolder = false }) {
            line.presses.press(PrinterAction.Files(PrinterFileWork.NewFolder(folder, it)))
        }
    }
}

private fun look(line: Line, folder: String, search: String) =
    line.ask {
        line.printer.openFolder(folder)

        if (search.isNotEmpty()) {
            line.printer.searchFiles(search)
        }
    }

@Composable
private fun WayHere(files: ShownFiles, onOpen: (String) -> Unit) {
    Row(Modifier.padding(horizontal = 16.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        files.way.dropLast(1).lastOrNull()?.let { above: ShownFolder ->
            PressButton("↑ ${above.name}", { onOpen(above.path) }, look = Look.BARE, spoken = above.name)
        }
        Quiet("${files.title} · ${files.words}", Modifier.padding(vertical = 8.dp))
    }
}

@Composable
private fun Rows(
    files: ShownFiles,
    line: Line,
    onAgain: () -> Unit,
    onOpenFolder: (String) -> Unit,
    onOpenFile: (String) -> Unit,
) {
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 16.dp)) {
        files.blank?.let { blank -> item(key = "blank") { NoFiles(blank, onAgain) } }
        itemsIndexed(files.rows, key = { _, file -> file.path }) { index, file ->
            if (index + ROWS_BEFORE_MORE >= files.rows.size) {
                LaunchedEffect(files.rows.size) { line.showing.showMoreFiles() }
            }

            FileRow(
                file,
                line.pictures,
                { if (file.isFolder) onOpenFolder(file.path) else onOpenFile(file.path) },
                { onOpenFile(file.path) },
            )
            HorizontalDivider(color = LocalPaint.current.border)
        }
    }
}

@Composable
private fun NoFiles(blank: ShownBlank, onAgain: () -> Unit) {
    Empty(R.drawable.icon_files, blank.title, blank.words) {
        if (blank.canTryAgain) {
            PressButton(stringResource(R.string.try_again), onAgain)
        }
    }
}
