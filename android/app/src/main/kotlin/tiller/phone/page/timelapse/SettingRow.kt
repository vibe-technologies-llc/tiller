package tiller.phone.page.timelapse

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import tiller.phone.part.Choice
import tiller.phone.part.HeldSwitch
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.part.ValueSlider
import tiller.phone.printer.Presses
import tiller.phone.shell.Sheet
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.PrinterAction
import uniffi.tiller_mobile.PrinterTimelapseDeed
import uniffi.tiller_mobile.ShownButton
import uniffi.tiller_mobile.ShownSettingKnob
import uniffi.tiller_mobile.ShownTimelapseSetting
import uniffi.tiller_mobile.showNumber

private const val MOST_SIDE_BY_SIDE = 3

@Composable
fun SettingRow(setting: ShownTimelapseSetting, presses: Presses) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        when (val knob = setting.knob) {
            is ShownSettingKnob.Switch -> {
                val turn = PrinterAction.Timelapse(PrinterTimelapseDeed.Turn(setting.setting, !knob.isOn))

                HeldSwitch(setting.label, knob.isOn, ShownButton(turn, setting.label, setting.refused, false), presses)
            }

            is ShownSettingKnob.Number ->
                ValueSlider(
                    setting.label,
                    setting.setting,
                    knob.value,
                    showNumber(knob.scale, knob.value),
                    knob.scale,
                    setting.refused,
                ) { value, answered ->
                    val set = PrinterTimelapseDeed.SetNumber(setting.setting, value)

                    presses.press(PrinterAction.Timelapse(set), answered)
                }

            is ShownSettingKnob.Choice -> Options(setting, knob, presses)
        }

        setting.help?.let { Quiet(it) }
        setting.refused?.let { Quiet(it) }
    }
}

@Composable
private fun Options(setting: ShownTimelapseSetting, knob: ShownSettingKnob.Choice, presses: Presses) {
    var isOpen by rememberSaveable(setting.setting) { mutableStateOf(false) }
    val chosen = knob.chosen?.toInt() ?: -1
    val choose = { index: Int ->
        val choice = PrinterTimelapseDeed.Choose(setting.setting, index.toUInt())

        presses.press(PrinterAction.Timelapse(choice))
    }

    if (knob.options.size <= MOST_SIDE_BY_SIDE) {
        Choice(setting.label, knob.options, chosen, choose)
        return
    }

    Text(setting.label)
    PressButton(
        knob.options.getOrElse(chosen) { "…" },
        { isOpen = true },
        Modifier.fillMaxWidth(),
        spoken = "${setting.label}: ${knob.options.getOrElse(chosen) { "" }}",
        refused = setting.refused,
    )

    if (isOpen) {
        Sheet(setting.label, { isOpen = false }) {
            knob.options.forEachIndexed { index, option ->
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 48.dp).selectable(index == chosen, role = Role.RadioButton) {
                        choose(index)
                        isOpen = false
                    },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(option, color = if (index == chosen) LocalPaint.current.accent else LocalPaint.current.text)
                }
            }
        }
    }
}
