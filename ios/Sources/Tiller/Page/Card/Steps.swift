import SwiftUI
import TillerMobile
import TillerPhone

struct SizeOfAStep: View {
    let strides: ShownStrides
    @Binding var typed: String
    let entered: ShownChosenStride

    var body: some View {
        Field(label: strides.label, text: $typed, problem: entered.problem, font: .figures, keyboard: .decimalPad)
        Choice(label: strides.label, names: strides.all.map(\.shown), chosen: chosen, isNamed: false) {
            typed = strides.all[$0].shown
        }
    }

    private var chosen: Int {
        entered.ready.map(Int.init) ?? -1
    }
}

struct BothWays: View {
    let stride: ShownStride
    let presses: Presses
    var fillsItsRoom = false

    var body: some View {
        ForEach([stride.back, stride.forth], id: \.spoken) { step in
            ActionButton(
                button: step.button,
                presses: presses,
                label: step.shown,
                spoken: step.spoken,
                fillsItsRoom: fillsItsRoom
            )
        }
    }
}

extension ShownStrides {
    var usualSize: String {
        all.indices.contains(Int(usual)) ? all[Int(usual)].shown : ""
    }
}
