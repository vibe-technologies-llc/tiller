import SwiftUI
import TillerMobile
import TillerPhone

struct LightsCard: View {
    let title: String
    let line: Line

    @SceneStorage("lights.colouring") private var colouring: String?

    var body: some View {
        let outputs = line.showing.outputs
        let chosen = outputs.lights.first { $0.id == colouring }

        Panel(title: title, isOld: outputs.isOld) {
            ForEach(outputs.lights, id: \.id) { light in
                VStack(alignment: .leading, spacing: 8) {
                    HeldSwitch(name: light.name, isOn: light.isOn, button: light.switch, presses: line.presses)
                    Leds(light: light)

                    if !light.channels.isEmpty {
                        PressButton(label: light.coloursLabel, spoken: "\(light.coloursLabel) of \(light.name)") {
                            colouring = light.id
                        }
                    }
                }
            }
        }
        .sheetBelowTheHeader(chosen?.name ?? "", isShown: chosen != nil, onDismiss: { colouring = nil }) {
            if let chosen {
                ColourSheet(light: chosen, line: line)
            }
        }
    }
}

private struct ColourSheet: View {
    let light: ShownLight
    let line: Line

    var body: some View {
        Leds(light: light)

        if let uneven = light.uneven {
            Quiet(uneven)
        }

        if let refused = light.switch.refused {
            Quiet(refused)
        }

        ForEach(light.channels, id: \.channel) { channel in
            ValueSlider(
                name: channel.label,
                reported: channel.value,
                reportedShown: channel.shown,
                scale: channel.scale,
                refused: light.switch.refused
            ) { percent, answered in
                if let action = try? line.printer.lightWith(id: light.id, channel: channel.channel, percent: percent) {
                    line.presses.press(action, answered: answered)
                }
            }
        }
    }
}

private struct Leds: View {
    let light: ShownLight

    @Environment(\.paint) private var paint

    var body: some View {
        if !light.leds.isEmpty {
            Canvas { canvas, size in
                let width = size.width / CGFloat(light.leds.count)

                for (index, colour) in light.leds.enumerated() {
                    let area = CGRect(x: CGFloat(index) * width, y: 0, width: width, height: size.height)

                    canvas.fill(Path(area), with: .color(colour.map { Color(css: $0) } ?? paint.ground))
                }

                canvas.stroke(Path(CGRect(origin: .zero, size: size)), with: .color(paint.border))
            }
            .frame(height: 12)
            .accessibilityHidden(true)
        }
    }
}
