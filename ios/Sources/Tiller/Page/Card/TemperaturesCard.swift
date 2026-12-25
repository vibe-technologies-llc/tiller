import SwiftUI
import TillerMobile
import TillerPhone

struct TemperaturesCard: View {
    let title: String
    let line: Line

    @Environment(\.paint) private var paint
    @SceneStorage("temperatures.isSetting") private var isSetting: String?

    var body: some View {
        let temperatures = line.showing.temperatures
        let target = target(in: temperatures)

        Panel(title: title, isOld: temperatures.isOld) {
            ForEach(temperatures.heaters, id: \.id) { heater in
                Reading(name: heater.name, about: heater.power, value: heater.temperature, isHot: heater.isOn) {
                    if heater.dial != nil {
                        TargetButton(name: heater.name, target: heater.target) { isSetting = heater.id }
                    }
                }
            }

            ForEach(temperatures.sensors, id: \.id) { sensor in
                Reading(name: sensor.name, value: sensor.temperature) {
                    if let target = sensor.target, sensor.dial != nil {
                        TargetButton(name: sensor.name, target: target) { isSetting = sensor.id }
                    }
                }
            }

            SensorRows(line: line, rows: temperatures.others)

            Curves(line: line)

            Flow {
                ForEach(line.showing.settings.presets, id: \.id) { preset in
                    ActionButton(button: preset.heat, presses: line.presses, label: preset.name, spoken: preset.spoken)
                }
            }
        }
        .sheetBelowTheHeader(target?.name ?? "", isShown: target != nil, onDismiss: { isSetting = nil }) {
            if let target {
                TargetSheet(target: target, presses: line.presses) { isSetting = nil }
            }
        }
    }

    private func target(in temperatures: ShownTemperatures) -> Target? {
        if let heater = temperatures.heaters.first(where: { $0.id == isSetting }), let dial = heater.dial {
            Target(id: heater.id, name: heater.name, dial: dial, turnOff: heater.turnOff)
        } else if let sensor = temperatures.sensors.first(where: { $0.id == isSetting }), let dial = sensor.dial {
            Target(id: sensor.id, name: sensor.name, dial: dial, turnOff: nil)
        } else {
            nil
        }
    }
}

private struct SensorRows: View {
    let line: Line
    let rows: [ShownSensorRow]

    var body: some View {
        if !rows.isEmpty {
            let traces = tracesNow

            ForEach(rows, id: \.key) { row in
                SensorRowView(row: row, trace: traces[row.key])
            }
        }
    }

    private var tracesNow: [String: ShownTrace] {
        _ = line.showing.curvesDrawnAnew

        return Dictionary(line.printer.sensorTraces().map { ($0.key, $0) }) { $1 }
    }
}

private struct SensorRowView: View {
    let row: ShownSensorRow
    let trace: ShownTrace?

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: 12) {
                names
                Spacer(minLength: 0)
                reading
            }

            VStack(alignment: .leading, spacing: 4) {
                names
                reading.frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
        .frame(minHeight: 44)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(row.spoken ?? "\(row.name), \(row.value)")
    }

    private var names: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(row.name)

            if let range = row.range {
                Quiet(range)
            }
        }
    }

    private var reading: some View {
        HStack(spacing: 12) {
            if let trace {
                Spark(trace: trace)
            }

            Text(row.value).font(.figures)
        }
    }
}

private struct Spark: View {
    let trace: ShownTrace

    @Environment(\.paint) private var paint

    var body: some View {
        Canvas { canvas, size in
            let across = size.width / trace.width
            let down = size.height / trace.height

            for stroke in trace.strokes {
                let points = stroke.map { CGPoint(x: $0.across * across, y: $0.down * down) }

                canvas.stroke(Path { $0.addLines(points) }, with: .color(paint.muted), lineWidth: 1.5)
            }
        }
        .frame(width: 72, height: 24)
    }
}

private struct Reading<Beside: View>: View {
    let name: String
    var about: String?
    let value: String
    var isHot = false
    @ViewBuilder let beside: Beside

    @Environment(\.paint) private var paint

    var body: some View {
        HStack(spacing: 12) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(name)

                    if let about {
                        Quiet(about)
                    }
                }

                Spacer(minLength: 0)
                Text(value).font(.figures).foregroundStyle(isHot ? paint.heat : paint.text)
            }
            .accessibilityElement(children: .combine)

            beside
        }
        .frame(minHeight: 44)
    }
}

private struct TargetButton: View {
    let name: String
    let target: String
    let onPress: () -> Void

    var body: some View {
        PressButton(label: target, spoken: "Set the target of \(name), \(target)", onPress: onPress)
    }
}
