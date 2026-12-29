package tiller.phone.shell

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.AwayStep
import uniffi.tiller_mobile.cloudflareSignInWords

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SigningInSheet(desk: Desk) {
    val step = desk.entry.current?.step ?: return
    val words = remember { cloudflareSignInWords() }

    Sheet(words.title, desk.entry::cancel) {
        when (step) {
            AwayStep.Asking -> Quiet(words.asking)

            is AwayStep.InTheBrowser -> {
                Quiet(words.browser)
                step.problem?.let { Quiet(it) }
            }

            is AwayStep.SetBack -> Quiet(step.words)
        }

        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            PressButton(stringResource(R.string.cancel), desk.entry::cancel)

            when (step) {
                AwayStep.Asking -> Unit
                is AwayStep.InTheBrowser -> PressButton(words.openAgain, desk.entry::openThePageAgain)
                is AwayStep.SetBack -> PressButton(words.again, desk.entry::again, look = Look.PRIMARY)
            }
        }
    }
}
