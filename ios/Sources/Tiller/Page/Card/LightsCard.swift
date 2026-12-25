import SwiftUI
import TillerPhone

struct LightsCard: View {
    let title: String
    let line: Line

    var body: some View {
        let outputs = line.showing.outputs

        Panel(title: title, isOld: outputs.isOld) {
            ForEach(outputs.lights, id: \.id) { light in
                HeldSwitch(name: light.name, isOn: light.isOn, button: light.switch, presses: line.presses)
            }
        }
    }
}
