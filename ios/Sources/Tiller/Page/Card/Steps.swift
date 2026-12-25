import SwiftUI
import TillerMobile
import TillerPhone

struct SizeOfAStep: View {
    let strides: ShownStrides
    @Binding var chosen: Int

    var body: some View {
        Choice(label: strides.label, names: strides.all.map(\.shown), chosen: chosen) { chosen = $0 }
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
    func stride(at chosen: Int) -> ShownStride? {
        all.indices.contains(chosen) ? all[chosen] : all.first
    }
}
