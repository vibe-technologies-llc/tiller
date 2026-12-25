package tiller.phone.page.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import uniffi.tiller_mobile.ShownQrCode

private const val QUIET_MODULES = 4

@Composable
fun QrPicture(code: ShownQrCode, spoken: String) {
    Canvas(Modifier.widthIn(max = 280.dp).fillMaxWidth().aspectRatio(1f).semantics { contentDescription = spoken }) {
        val side = code.side.toInt()
        val module = size.width / (side + 2 * QUIET_MODULES)

        drawRect(Color.White)
        code.dark.forEachIndexed { index, isDark ->
            if (isDark) {
                val across = index % side + QUIET_MODULES
                val down = index / side + QUIET_MODULES

                drawRect(Color.Black, Offset(across * module, down * module), Size(module + 1f, module + 1f))
            }
        }
    }
}
