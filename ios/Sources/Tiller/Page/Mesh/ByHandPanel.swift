import SwiftUI
import TillerMobile
import TillerPhone

struct ByHandPanel: View {
    let byHand: ShownByHand
    let presses: Presses

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        Panel(title: byHand.title, isOld: byHand.isOld) {
            if let reason = byHand.sharedRefusal {
                Quiet(reason)
            }

            if let point = byHand.point {
                Text(point)
                    .font(.heading)
                    .monospacedDigit()
                    .foregroundStyle(paint.accent)
                    .fixedSize(horizontal: false, vertical: true)
            }

            VStack(alignment: .leading, spacing: 6) {
                HeightRow(label: byHand.currentLabel, value: byHand.height, isProminent: true)
                HeightRow(label: byHand.belowLabel, value: byHand.lower)
                HeightRow(label: byHand.aboveLabel, value: byHand.upper)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(paint.ground, in: shape)
            .overlay { shape.strokeBorder(paint.border) }

            Quiet(byHand.guide)

            StepGroup(label: byHand.lowerLabel, buttons: byHand.lowerSteps, presses: presses)
            StepGroup(label: byHand.raiseLabel, buttons: byHand.raiseSteps, presses: presses)
            StepGroup(label: byHand.halfwayLabel, buttons: [byHand.bisectDown, byHand.bisectUp], presses: presses)

            Flow {
                ActionButton(
                    button: byHand.accept.button,
                    presses: presses,
                    look: .primary,
                    spoken: byHand.accept.spoken
                )
                ActionButton(
                    button: byHand.abort.button,
                    presses: presses,
                    spoken: byHand.abort.spoken
                )
            }

            Quiet(byHand.afterAccept)
        }
    }
}

private struct HeightRow: View {
    let label: String
    let value: String
    var isProminent = false

    var body: some View {
        Beside {
            Quiet(label)
                .frame(maxWidth: .infinity, alignment: .leading)
            Text(value)
                .font(isProminent ? .share : .figures)
                .fixedSize(horizontal: false, vertical: true)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct StepGroup: View {
    let label: String
    let buttons: [ShownHandButton]
    let presses: Presses

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Quiet(label)

            Flow {
                ForEach(buttons, id: \.button.label) { hand in
                    ActionButton(button: hand.button, presses: presses, spoken: hand.spoken)
                }
            }
        }
    }
}
