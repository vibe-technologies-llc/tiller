import SwiftUI
import TillerMobile
import TillerPhone

struct MoveCard: View {
    let title: String
    let line: Line

    var body: some View {
        let movement = line.showing.movement

        Panel(title: title, isOld: movement.isOld) {
            Axes(key: "move.across", movement: movement, isUpAndDown: false, line: line)
            Axes(key: "move.upAndDown", movement: movement, isUpAndDown: true, line: line)

            Beside {
                Quiet(movement.readinessToMove).frame(maxWidth: .infinity, alignment: .leading)
                ActionButton(button: movement.homeAll, presses: line.presses)
            }
        }
    }
}

private struct Axes: View {
    let axes: [ShownAxis]
    let movement: ShownMovement
    let line: Line

    @SceneStorage private var typed: String

    init(key: String, movement: ShownMovement, isUpAndDown: Bool, line: Line) {
        axes = movement.axes.filter { ($0.axis == .z) == isUpAndDown }
        self.movement = movement
        self.line = line
        _typed = SceneStorage(wrappedValue: axes.first?.strides.usualSize ?? "", key)
    }

    var body: some View {
        let entered = axes.map { line.printer.chosenStride(kind: $0.axis.strideKind, text: typed) }

        if let first = axes.first, let firstEntered = entered.first {
            SizeOfAStep(strides: first.strides, typed: $typed, entered: firstEntered)

            ForEach(Array(zip(axes, entered)), id: \.0.axis) { axis, chosen in
                AxisRow(axis: axis, stride: chosen.stride, presses: line.presses)
            }
        }
    }
}

extension PrinterAxis {
    fileprivate var strideKind: StrideKind {
        switch self {
        case .x: .x
        case .y: .y
        case .z: .z
        }
    }
}

private struct AxisRow: View {
    let axis: ShownAxis
    let stride: ShownStride
    let presses: Presses

    @Environment(\.paint) private var paint

    var body: some View {
        Beside {
            HStack(spacing: 8) {
                Text(axis.name).foregroundStyle(paint.muted)
                Text(axis.position)
                    .font(.figures)
                    .foregroundStyle(axis.isHomed ? paint.text : paint.muted)
                    .lineLimit(1)
                Spacer(minLength: 0)
            }
            .accessibilityElement(children: .combine)

            Flow(gap: 6) {
                BothWays(stride: stride, presses: presses)

                ActionButton(button: axis.home, presses: presses, label: "Home")
            }
            .layoutPriority(1)
        }
    }
}
