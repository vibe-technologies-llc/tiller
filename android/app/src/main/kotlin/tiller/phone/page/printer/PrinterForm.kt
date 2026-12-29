package tiller.phone.page.printer

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import tiller.phone.Desk
import tiller.phone.R
import tiller.phone.part.Field
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.store.SavedPrinter
import uniffi.tiller_mobile.MobileException
import uniffi.tiller_mobile.checkAuthority
import uniffi.tiller_mobile.nameOf
import uniffi.tiller_mobile.readAddress
import uniffi.tiller_mobile.readAwayAddress

@Composable
fun PrinterForm(desk: Desk, printer: SavedPrinter?, onGivenUp: () -> Unit, onDone: () -> Unit) {
    var address by rememberSaveable { mutableStateOf(printer?.address.orEmpty()) }
    var name by rememberSaveable { mutableStateOf(printer?.name.orEmpty()) }
    var authority by rememberSaveable { mutableStateOf(printer?.authority) }
    var away by rememberSaveable { mutableStateOf(printer?.away.orEmpty()) }
    var awayMisfit by rememberSaveable { mutableStateOf<String?>(null) }
    var misfit by rememberSaveable { mutableStateOf<String?>(null) }
    var authorityMisfit by rememberSaveable { mutableStateOf<String?>(null) }

    val enter = enter@{
        val read =
            try {
                readAddress(address)
            } catch (problem: MobileException) {
                misfit = problem.message
                return@enter
            }
        val outside =
            try {
                away.takeIf(String::isNotBlank)?.let(::readAwayAddress)
            } catch (problem: MobileException) {
                awayMisfit = problem.message
                return@enter
            }

        try {
            val named = nameOf(name, read)

            if (printer == null) {
                desk.add(named, read, outside, authority)
            } else {
                desk.change(printer.copy(name = named, address = read, away = outside, authority = authority))
            }

            onDone()
        } catch (problem: MobileException) {
            misfit = problem.message
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        Arrangement.spacedBy(12.dp),
    ) {
        Text(
            if (printer == null) stringResource(R.string.add_a_printer) else printer.name,
            style = MaterialTheme.typography.titleLarge,
        )
        Field(
            stringResource(R.string.address),
            address,
            {
                address = it
                misfit = null
            },
            example = stringResource(R.string.address_example),
            problem = misfit,
            keyboard = KeyboardType.Uri,
            enter = ImeAction.Next,
        )
        Quiet(stringResource(R.string.address_help))
        Field(
            stringResource(R.string.address_outside),
            away,
            {
                away = it
                awayMisfit = null
            },
            example = stringResource(R.string.address_outside_example),
            problem = awayMisfit,
            keyboard = KeyboardType.Uri,
            enter = ImeAction.Next,
        )
        Quiet(stringResource(R.string.address_outside_help))
        Field(stringResource(R.string.name), name, { name = it }, onEnter = enter)
        Quiet(stringResource(R.string.name_help))
        Authority(
            authority,
            authorityMisfit,
            onChosen = { chosen ->
                try {
                    checkAuthority(chosen)
                    authority = chosen
                    authorityMisfit = null
                } catch (problem: MobileException) {
                    authorityMisfit = problem.message
                }
            },
            onUnread = { authorityMisfit = it },
            onForgotten = {
                authority = null
                authorityMisfit = null
            },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PressButton(stringResource(R.string.cancel), onGivenUp)
            PressButton(stringResource(if (printer == null) R.string.add else R.string.save), enter, look = Look.PRIMARY)
        }
    }
}
