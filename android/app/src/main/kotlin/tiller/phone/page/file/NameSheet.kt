package tiller.phone.page.file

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
import tiller.phone.R
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.shell.Sheet

@Composable
fun NameSheet(title: String, yes: String, now: String, onDone: () -> Unit, onName: (String) -> Unit) {
    var typed by rememberSaveable { mutableStateOf(now) }

    val enter = {
        onName(typed)
        onDone()
    }

    Sheet(title, onDone) {
        val focus = remember { FocusRequester() }

        LaunchedEffect(focus) { focus.requestFocus() }

        Field(stringResource(R.string.name), typed, { typed = it }, Modifier.focusRequester(focus), onEnter = enter)
        PressButton(yes, enter, look = Look.PRIMARY)
    }
}
