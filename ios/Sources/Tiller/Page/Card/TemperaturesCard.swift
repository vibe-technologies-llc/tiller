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

            ForEach(temperatures.others, id: \.key) { other in
                Reading(name: other.name, value: other.value) {}
            }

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
