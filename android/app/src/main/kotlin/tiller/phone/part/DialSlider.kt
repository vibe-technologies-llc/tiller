package tiller.phone.part

import androidx.compose.runtime.Composable
import tiller.phone.printer.Presses
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.ShownDial

@Composable
fun DialSlider(name: String, dial: ShownDial, presses: Presses, aside: String? = null) {
    ValueSlider(name, dial.control, dial.value, dial.shown, dial.scale, dial.refused, aside) { value, answered ->
        presses.press(PrinterAction.Tune(dial.control, value), answered)
    }
}
