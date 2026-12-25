import SwiftUI
import TillerMobile
import TillerPhone

struct UnitsSection: View {
    let line: Line

    var body: some View {
        let settings = line.showing.settings

        if let refused = settings.refused {
            Quiet(refused)
        }

        ForEach(settings.units, id: \.label) { unit in
            Choice(
                label: unit.label,
                names: unit.choices.map(\.label),
                chosen: unit.choices.firstIndex(where: \.isOn) ?? -1
            ) { chosen in
                line.presses.press(unit.choices[chosen].choose.action)
            }
            .disabled(settings.refused != nil)
        }
    }
}
