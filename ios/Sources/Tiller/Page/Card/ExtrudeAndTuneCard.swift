import SwiftUI
import TillerMobile
import TillerPhone

struct ExtrudeAndTuneCard: View {
    let title: String
    let line: Line

    var body: some View {
        let movement = line.showing.movement

        Panel(title: title, isOld: movement.isOld) {
            if let refused = movement.refused {
                Quiet(refused)
            }

            Steps(key: "tune.filament", strides: movement.filament, presses: line.presses)

            if movement.refused == nil {
                Quiet(movement.readinessToExtrude)
            }

            Rule()
            ZOffset(movement: movement, presses: line.presses)
            Steps(key: "tune.offset", strides: movement.offset, presses: line.presses)

            Rule()
            DialSlider(name: "Speed", dial: movement.speed, presses: line.presses)
            DialSlider(name: "Flow", dial: movement.flow, presses: line.presses)
        }
    }
}

private struct Steps: View {
    let strides: ShownStrides
    let presses: Presses

    @SceneStorage private var chosen: Int

    init(key: String, strides: ShownStrides, presses: Presses) {
        self.strides = strides
        self.presses = presses
        _chosen = SceneStorage(wrappedValue: Int(strides.usual), key)
    }

    var body: some View {
        SizeOfAStep(strides: strides, chosen: $chosen)

        if let stride = strides.stride(at: chosen) {
            Beside { BothWays(stride: stride, presses: presses, fillsItsRoom: true) }
        }
    }
}

private struct ZOffset: View {
    let movement: ShownMovement
    let presses: Presses

    var body: some View {
        Beside {
            HStack(spacing: 12) {
                Text("Z offset").font(.heading)
                Spacer(minLength: 0)
                Text(movement.zOffset).font(.figures)
            }
            .accessibilityElement(children: .combine)

            ActionButton(
                button: movement.clearZOffset,
                presses: presses,
                label: "Clear",
                look: .bare,
                spoken: "Clear the Z offset"
            )

            if let keep = movement.keepZOffset {
                ActionButton(button: keep, presses: presses, label: "Keep", look: .bare, spoken: "Keep the Z offset")
            }
        }
    }
}
