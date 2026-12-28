package tiller.phone.page.card

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.ActionButton
import tiller.phone.part.LabeledRow
import tiller.phone.part.Panel
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.Figures
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.ShownDial
import uniffi.tiller_mobile.ShownSensorRow
import uniffi.tiller_mobile.ShownTrace

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TemperaturesCard(title: String, line: Line) {
    val temperatures = line.showing.temperatures
    val paint = LocalPaint.current
    var isSetting by rememberSaveable { mutableStateOf<String?>(null) }

    Panel(title, temperatures.isOld) {
        temperatures.heaters.forEach { heater ->
            val ink = if (heater.isOn) paint.heat else paint.text

            Reading(heater.name, heater.temperature, ink, heater.target, heater.dial, heater.power) {
                isSetting = heater.id
            }
        }
        temperatures.sensors.forEach { sensor ->
            Reading(sensor.name, sensor.temperature, paint.text, sensor.target, sensor.dial) {
                isSetting = sensor.id
            }
        }
        SensorRows(line, temperatures.others)

        Curves(line)

        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            line.showing.settings.presets.forEach { preset ->
                ActionButton(preset.heat, line.presses, label = preset.name, spoken = preset.spoken)
            }
        }
    }

    val heater = temperatures.heaters.find { it.id == isSetting }
    val sensor = temperatures.sensors.find { it.id == isSetting }
    val name = heater?.name ?: sensor?.name
    val dial = heater?.dial ?: sensor?.dial

    if (name != null && dial != null) {
        TargetSheet(name, dial, heater?.turnOff, line.presses) { isSetting = null }
    }
}

@Composable
private fun SensorRows(line: Line, rows: List<ShownSensorRow>) {
    if (rows.isEmpty()) return

    val traces =
        remember(line, line.showing.curvesDrawnAnew) { line.printer.sensorTraces().associateBy(ShownTrace::key) }

    rows.forEach { SensorRow(it, traces[it.key]) }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SensorRow(row: ShownSensorRow, trace: ShownTrace?) {
    val paint = LocalPaint.current

    LabeledRow(
        leading = {
            Column {
                Text(row.name)
                row.range?.let { Quiet(it) }
            }
        },
        trailing = {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                if (trace != null) {
                    Spark(trace, row.spoken.orEmpty())
                }

                Text(
                    row.value,
                    color = paint.text,
                    style = MaterialTheme.typography.bodyLarge.merge(Figures),
                    softWrap = false,
                )
            }
        },
        modifier = Modifier.heightIn(min = 48.dp),
    )
}

@Composable
private fun Spark(trace: ShownTrace, spoken: String) {
    val ink = LocalPaint.current.muted

    Canvas(Modifier.size(72.dp, 24.dp).semantics { contentDescription = spoken }) {
        val across = size.width / trace.width.toFloat()
        val down = size.height / trace.height.toFloat()

        trace.strokes.forEach { stroke ->
            val path = Path()

            stroke.forEachIndexed { index, point ->
                val (x, y) = point.across.toFloat() * across to point.down.toFloat() * down

                if (index == 0) path.moveTo(x, y) else path.lineTo(x, y)
            }
            drawPath(path, ink, style = Stroke(1.5.dp.toPx()))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Reading(
    name: String,
    temperature: String,
    ink: Color,
    target: String? = null,
    dial: ShownDial? = null,
    power: String? = null,
    onSet: () -> Unit = {},
) {
    LabeledRow(
        leading = {
            Column {
                Text(name)
                power?.let { Quiet(it) }
            }
        },
        trailing = {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    temperature,
                    color = ink,
                    style = MaterialTheme.typography.bodyLarge.merge(Figures),
                    softWrap = false,
                )

                if (target != null && dial != null) {
                    PressButton(target, onSet, spoken = stringResource(R.string.target_of, name) + ", $target")
                }
            }
        },
        modifier = Modifier.heightIn(min = 48.dp),
    )
}
