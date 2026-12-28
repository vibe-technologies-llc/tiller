package tiller.phone.page.card

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Presses
import tiller.phone.shell.Sheet
import tiller.phone.theme.Figures
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownButton
import uniffi.tiller_mobile.ShownDial
import uniffi.tiller_mobile.TypedNumber
import uniffi.tiller_mobile.readSetting
import uniffi.tiller_mobile.writtenNumber

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TargetSheet(name: String, dial: ShownDial, turnOff: ShownButton?, presses: Presses, onDone: () -> Unit) {
    var typed by rememberSaveable { mutableStateOf("") }
    var problem by rememberSaveable { mutableStateOf<String?>(null) }

    val enter = {
        when (val read = readSetting(dial, typed)) {
            is TypedNumber.Misfit -> problem = read.words

            is TypedNumber.Fits -> {
                presses.press(PrinterAction.Tune(dial.control, read.value))
                onDone()
            }
        }
    }

    Sheet(name, onDone) {
        val focus = remember { FocusRequester() }

        LaunchedEffect(focus) { focus.requestFocus() }

        Field(
            stringResource(R.string.target, dial.scale.unit),
            typed,
            {
                typed = it
                problem = null
            },
            Modifier.focusRequester(focus),
            example = writtenNumber(dial.scale, dial.value),
            problem = problem,
            style = Figures,
            keyboard = KeyboardType.Decimal,
            onEnter = enter,
        )
        dial.refused?.let { Quiet(it) }
        FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
            turnOff?.let {
                PressButton(
                    stringResource(R.string.turn_off),
                    {
                        presses.press(it.action)
                        onDone()
                    },
                    Modifier.widthIn(min = 132.dp).weight(1f),
                    refused = it.refused,
                )
            }
            PressButton(
                stringResource(R.string.set),
                enter,
                Modifier.widthIn(min = 132.dp).weight(1f),
                Look.PRIMARY,
                refused = dial.refused,
            )
        }
    }
}
