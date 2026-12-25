import SwiftUI
import TillerMobile
import TillerPhone

struct MoveCard: View {
    let title: String
    let line: Line

    var body: some View {
        let movement = line.showing.movement

        Panel(title: title, isOld: movement.isOld) {
            Axes(key: "move.across", axes: movement.axes.filter { $0.axis != .z }, presses: line.presses)
            Axes(key: "move.upAndDown", axes: movement.axes.filter { $0.axis == .z }, presses: line.presses)

            Beside {
                Quiet(movement.readinessToMove).frame(maxWidth: .infinity, alignment: .leading)
                ActionButton(button: movement.homeAll, presses: line.presses)
            }
        }
    }
}

private struct Axes: View {
    let axes: [ShownAxis]
    let presses: Presses

    @SceneStorage private var chosen: Int

    init(key: String, axes: [ShownAxis], presses: Presses) {
        self.axes = axes
        self.presses = presses
        _chosen = SceneStorage(wrappedValue: Int(axes.first?.strides.usual ?? 0), key)
    }

    var body: some View {
        if let first = axes.first {
            SizeOfAStep(strides: first.strides, chosen: $chosen)

            ForEach(axes, id: \.axis) { axis in
                AxisRow(axis: axis, stride: axis.strides.stride(at: chosen), presses: presses)
            }
        }
    }
}

private struct AxisRow: View {
    let axis: ShownAxis
    let stride: ShownStride?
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
                if let stride {
                    BothWays(stride: stride, presses: presses)
                }

                ActionButton(button: axis.home, presses: presses, label: "Home")
            }
            .layoutPriority(1)
        }
    }
}
