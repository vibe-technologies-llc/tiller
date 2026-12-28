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

            Steps(key: "tune.filament", movement: movement, kind: .filament, line: line)

            if movement.refused == nil {
                Quiet(movement.readinessToExtrude)
            }

            Rule()
            ZOffset(movement: movement, presses: line.presses)
            Steps(key: "tune.offset", movement: movement, kind: .zOffset, line: line)

            Rule()
            TypedDialSlider(name: "Speed", dial: movement.speed, presses: line.presses)
            TypedDialSlider(name: "Flow", dial: movement.flow, presses: line.presses)
        }
    }
}

private struct Steps: View {
    let strides: ShownStrides
    let movement: ShownMovement
    let kind: StrideKind
    let line: Line

    @SceneStorage private var typed: String

    init(key: String, movement: ShownMovement, kind: StrideKind, line: Line) {
        strides = kind == .filament ? movement.filament : movement.offset
        self.movement = movement
        self.kind = kind
        self.line = line
        _typed = SceneStorage(wrappedValue: strides.usualSize, key)
    }

    var body: some View {
        let entered = line.printer.chosenStride(kind: kind, text: typed)

        SizeOfAStep(strides: strides, typed: $typed, entered: entered)
        Beside { BothWays(stride: entered.stride, presses: line.presses, fillsItsRoom: true) }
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
