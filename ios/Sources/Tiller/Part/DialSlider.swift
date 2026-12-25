import SwiftUI
import TillerMobile
import TillerPhone

struct DialSlider: View {
    let name: String
    let dial: ShownDial
    let presses: Presses
    var aside: String?

    var body: some View {
        ValueSlider(
            name: name,
            reported: dial.value,
            reportedShown: dial.shown,
            scale: dial.scale,
            refused: dial.refused,
            aside: aside
        ) { value, answered in
            presses.press(.tune(control: dial.control, value: value), answered: answered)
        }
    }
}
