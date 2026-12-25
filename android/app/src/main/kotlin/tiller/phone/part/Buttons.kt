package tiller.phone.part

import androidx.annotation.DrawableRes
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import tiller.phone.printer.Presses
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownButton

enum class Look {
    PLAIN,
    PRIMARY,
    DANGER,
    BARE,
}

private const val REFUSED = 0.45f

@Composable
fun PressButton(
    label: String,
    onPress: () -> Unit,
    modifier: Modifier = Modifier,
    look: Look = Look.PLAIN,
    spoken: String = label,
    refused: String? = null,
) {
    val paint = LocalPaint.current
    val ink =
        when (look) {
            Look.PLAIN -> paint.text
            Look.PRIMARY -> paint.accentInk
            Look.DANGER -> paint.danger
            Look.BARE -> paint.accent
        }
    val ground = if (look == Look.PRIMARY) paint.accent else Color.Transparent
    val edge =
        when (look) {
            Look.PLAIN -> BorderStroke(1.dp, paint.border)
            Look.DANGER -> BorderStroke(1.dp, paint.danger)
            Look.PRIMARY,
            Look.BARE -> null
        }
    val strength = if (refused == null) 1f else REFUSED

    Button(
        onClick = onPress,
        modifier =
            modifier.heightIn(min = 48.dp).widthIn(min = 48.dp).semantics {
                contentDescription = spoken
                refused?.let { stateDescription = it }
            },
        shape = MaterialTheme.shapes.small,
        colors =
            ButtonDefaults.buttonColors(
                containerColor = ground.copy(alpha = ground.alpha * strength),
                contentColor = ink.copy(alpha = strength),
            ),
        border = edge,
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
    ) {
        Text(label, maxLines = 2, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
    }
}

@Composable
fun ActionButton(
    button: ShownButton,
    presses: Presses,
    modifier: Modifier = Modifier,
    label: String = button.label,
    look: Look = Look.PLAIN,
    spoken: String = button.label,
) {
    PressButton(label, { presses.press(button.action) }, modifier, look, spoken, button.refused)
}

@Composable
fun GlyphButton(@DrawableRes icon: Int, spoken: String, onPress: () -> Unit, modifier: Modifier = Modifier) {
    IconButton(onPress, modifier.semantics { contentDescription = spoken }) { Glyph(icon) }
}

@Composable
fun SheetButton(
    button: ShownButton,
    presses: Presses,
    onDone: () -> Unit,
    look: Look = Look.PLAIN,
) {
    PressButton(
        button.label,
        {
            presses.press(button.action)
            onDone()
        },
        Modifier.fillMaxWidth(),
        look,
        refused = button.refused,
    )
    button.refused?.let { Quiet(it) }
}
