package tiller.phone.page.settings

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.foundation.ScrollState
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SecretField
import tiller.phone.printer.Line
import uniffi.tiller_mobile.Pressed

@Stable
class Typing {
    var count by mutableIntStateOf(0)
        private set

    fun changed() {
        count += 1
    }
}

@Composable fun rememberTyping() = remember { Typing() }

@Composable
fun <T> shownAs(line: Line, typing: Typing, read: () -> T): T =
    remember(typing.count, line.showing.settingsRead, line.showing.historyRead) { read() }

fun save(line: Line, typing: Typing, deed: () -> Pressed?) = line.answer(deed) { typing.changed() }

@Composable
fun TypedField(
    label: String,
    typing: Typing,
    held: () -> String,
    type: (String) -> Unit,
    modifier: Modifier = Modifier,
    example: String? = null,
    problem: String? = null,
    keyboard: KeyboardType = KeyboardType.Text,
    onEnter: () -> Unit = {},
) {
    var text by rememberSaveable { mutableStateOf(held()) }

    LaunchedEffect(Unit) {
        if (held() != text) {
            type(text)
            typing.changed()
        }
    }

    Field(
        label,
        text,
        {
            text = it
            type(it)
            typing.changed()
        },
        modifier,
        example = example,
        problem = problem,
        keyboard = keyboard,
        enter = ImeAction.Done,
        onEnter = onEnter,
    )
}

@Composable
fun TypedSecret(
    label: String,
    typing: Typing,
    held: () -> String,
    type: (String) -> Unit,
    problem: String? = null,
    example: String? = null,
) {
    SecretField(
        label,
        held(),
        {
            type(it)
            typing.changed()
        },
        problem = problem,
        example = example,
    )
}

@Composable
fun FormButtons(
    back: String,
    save: String,
    refused: String?,
    isWaiting: Boolean,
    onBack: () -> Unit,
    onSave: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        refused?.let { Quiet(it) }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
            PressButton(back, onBack, Modifier.weight(1f))
            PressButton(save, { if (!isWaiting) onSave() }, Modifier.weight(1f), Look.PRIMARY, refused = refused)
        }
    }
}

@Composable
fun ClosedOnceKept(isKept: Boolean, onClose: () -> Unit) {
    LaunchedEffect(isKept) {
        if (isKept) {
            onClose()
        }
    }
}

val LocalSectionScroll = staticCompositionLocalOf<ScrollState> { error("outside a section of the settings") }

@Composable
fun OverTheList(onClose: () -> Unit) {
    val scroll = LocalSectionScroll.current
    var isAtTheTop by rememberSaveable { mutableStateOf(false) }

    BackHandler(onBack = onClose)
    LaunchedEffect(scroll) {
        if (!isAtTheTop) {
            scroll.scrollTo(0)
            isAtTheTop = true
        }
    }
}
