package tiller.phone.page.printer

import android.content.ContentResolver
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import tiller.phone.R
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.theme.LocalPaint

private const val LARGEST_AUTHORITY = 256 * 1024

@Composable
fun Authority(
    chosen: String?,
    misfit: String?,
    onChosen: (String) -> Unit,
    onUnread: (String) -> Unit,
    onForgotten: () -> Unit,
) {
    val resolver = LocalContext.current.contentResolver
    val scope = rememberCoroutineScope()
    val cannotBeRead = stringResource(R.string.authority_unread)

    val picker =
        rememberLauncherForActivityResult(OpenDocument()) { file ->
            if (file != null) {
                scope.launch {
                    when (val text = resolver.read(file)) {
                        null -> onUnread(cannotBeRead)
                        else -> onChosen(text)
                    }
                }
            }
        }

    Quiet(stringResource(if (chosen == null) R.string.authority_help else R.string.authority_chosen))
    misfit?.let { Text(it, color = LocalPaint.current.danger) }

    if (chosen == null) {
        PressButton(stringResource(R.string.choose_authority), { picker.launch(arrayOf("*/*")) }, look = Look.BARE)
    } else {
        PressButton(stringResource(R.string.authority_forget), onForgotten, look = Look.BARE)
    }
}

private suspend fun ContentResolver.read(file: Uri): String? =
    withContext(Dispatchers.IO) {
        try {
            openInputStream(file)?.use { stream ->
                stream.readAtMost(LARGEST_AUTHORITY + 1).takeIf { it.size <= LARGEST_AUTHORITY }?.decodeToString()
            }
        } catch (_: IOException) {
            null
        } catch (_: SecurityException) {
            null
        }
    }

private fun InputStream.readAtMost(most: Int): ByteArray {
    val read = ByteArrayOutputStream()
    val piece = ByteArray(DEFAULT_BUFFER_SIZE)

    while (read.size() < most) {
        val count = read(piece, 0, minOf(piece.size, most - read.size()))

        if (count < 0) {
            break
        }

        read.write(piece, 0, count)
    }

    return read.toByteArray()
}
