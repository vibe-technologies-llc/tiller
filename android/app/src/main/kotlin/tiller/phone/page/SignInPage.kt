package tiller.phone.page

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.part.Choice
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.SecretField
import tiller.phone.printer.Line
import uniffi.tiller_mobile.MobileException

@Composable
fun SignInPage(line: Line) {
    val shown = line.showing.signIn
    var way by rememberSaveable { mutableStateOf(0) }
    var username by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var apiKey by remember { mutableStateOf("") }
    var source by rememberSaveable { mutableStateOf("") }
    var problem by rememberSaveable { mutableStateOf<String?>(null) }
    var attempts by remember { mutableStateOf(0) }

    fun submitAndForget() {
        submit(line, way, username, password, apiKey, source) { problem = it }
        password = ""
        apiKey = ""
        attempts += 1
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Panel(shown.headline) {
            Quiet(shown.words)
            shown.unprotected?.let { Quiet(it) }
            shown.refused?.let { Quiet(it) }
            line.troubleOfSignIn?.let { Quiet(it) }

            Choice(shown.way, shown.ways, way, { way = it; problem = null })

            if (way == 0) {
                key(attempts) {
                    SecretField(
                        shown.apiKey,
                        apiKey,
                        { apiKey = it; problem = null },
                        Modifier.fillsAs(ContentType.Password),
                        problem = problem,
                    )
                }
            } else {
                Field(
                    shown.username,
                    username,
                    { username = it; problem = null },
                    Modifier.fillsAs(ContentType.Username),
                    problem = problem,
                )
                key(attempts) {
                    SecretField(
                        shown.password,
                        password,
                        { password = it; problem = null },
                        Modifier.fillsAs(ContentType.Password),
                    )
                }
                if (shown.sources.isNotEmpty()) {
                    val chosen = shown.sources.indexOf(source).coerceAtLeast(0)

                    Choice(shown.source, shown.sources, chosen, { source = shown.sources[it] })
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PressButton(shown.signIn, ::submitAndForget, look = Look.PRIMARY)
            }
        }
    }
}

private fun Modifier.fillsAs(type: ContentType): Modifier = semantics { contentType = type }

private fun submit(
    line: Line,
    way: Int,
    username: String,
    password: String,
    apiKey: String,
    source: String,
    refused: (String) -> Unit,
) {
    try {
        if (way == 0) {
            line.printer.signInWithApiKey(apiKey)
        } else {
            line.printer.signIn(username, password, source.trim().ifEmpty { null })
        }
    } catch (problem: MobileException) {
        refused(problem.message.orEmpty())
    }
}
