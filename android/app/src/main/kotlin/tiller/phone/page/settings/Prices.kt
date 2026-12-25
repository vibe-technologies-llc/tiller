package tiller.phone.page.settings

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.text.input.KeyboardType
import tiller.phone.part.Choice
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.Words
import uniffi.tiller_mobile.PrinterPriceForm
import uniffi.tiller_mobile.PrinterSpan

private const val PRICES = "prices"
private const val ANY_SIZE = 1.0

@Composable
fun PricesSection(line: Line, onDone: () -> Unit) {
    val statistics =
        remember(line, line.showing.historyRead) { line.printer.statistics(PrinterSpan.ALL, ANY_SIZE, ANY_SIZE) }
    val entry = statistics.prices

    LaunchedEffect(line) { line.ask { line.printer.readStatistics(PrinterSpan.ALL) } }

    val refused = entry.refused

    if (refused != null) {
        Quiet(refused)
        return
    }

    val form = line.forms.held(PRICES) { line.printer.changePrices() } ?: return

    PriceEditor(line, form) {
        line.forms.drop(PRICES)
        onDone()
    }
}

@Composable
private fun PriceEditor(line: Line, form: PrinterPriceForm, onClose: () -> Unit) {
    val typing = rememberTyping()
    val shown = shownAs(line, typing) { form.shown() }

    OverTheList(onClose)
    ClosedOnceKept(shown.isKept, onClose)

    Text(shown.title, style = MaterialTheme.typography.titleSmall)
    Quiet(shown.about)
    TypedField(
        shown.signLabel,
        typing,
        form::sign,
        form::typeSign,
        example = shown.signExample,
        problem = shown.signProblem,
    )
    if (shown.styles.isNotEmpty()) {
        Choice(
            shown.writtenLabel,
            shown.styles,
            shown.style.toInt(),
            {
                form.chooseStyle(it.toUInt())
                typing.changed()
            },
            style = Words.bodyMedium,
        )
    }

    Text(shown.perKilogramLabel)
    shown.materials.forEachIndexed { index, material ->
        key(material.material) {
            TypedField(
                material.material,
                typing,
                { form.price(index.toUInt()) },
                { form.typePrice(index.toUInt(), it) },
                example = shown.noPriceExample,
                problem = material.problem,
                keyboard = KeyboardType.Decimal,
            )
        }
    }
    FormButtons(shown.backLabel, shown.saveLabel, shown.refused, shown.isWaiting, onClose) {
        save(line, typing, form::save)
    }
}
