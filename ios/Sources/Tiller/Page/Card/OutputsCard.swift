import SwiftUI
import TillerMobile
import TillerPhone

struct OutputsCard: View {
    let title: String
    let line: Line

    var body: some View {
        let outputs = line.showing.outputs

        Panel(title: title, isOld: outputs.isOld) {
            if let refused = outputs.refused {
                Quiet(refused)
            }

            ForEach(outputs.fans, id: \.id) { FanRow(fan: $0, presses: line.presses) }

            ForEach(outputs.pins, id: \.id) { pin in
                if let dial = pin.dial {
                    DialSlider(name: pin.name, dial: dial, presses: line.presses)
                } else {
                    HeldSwitch(name: pin.name, isOn: pin.isOn, button: pin.switch, presses: line.presses)
                }
            }

            ForEach(outputs.filamentSensors, id: \.id) { sensor in
                HStack(spacing: 12) {
                    Text(sensor.name)
                    Spacer(minLength: 0)
                    StateWords(words: sensor.words, tone: sensor.tone)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}

private struct FanRow: View {
    let fan: ShownFan
    let presses: Presses

    var body: some View {
        if fan.isSettable {
            DialSlider(name: fan.name, dial: fan.dial, presses: presses, aside: fan.turns)
        } else {
            HStack(spacing: 12) {
                Text(fan.name)
                Spacer(minLength: 0)

                if let turns = fan.turns {
                    Quiet(turns)
                }

                Text(fan.dial.shown).font(.figures)
            }
            .accessibilityElement(children: .combine)
        }
    }
}
