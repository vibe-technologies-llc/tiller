import SwiftUI
import TillerPhone

struct Question: View {
    let presses: Presses

    var body: some View {
        let question = presses.asked?.question

        Color.clear
            .allowsHitTesting(false)
            .sheetBelowTheHeader(question?.title ?? "", isShown: question != nil, onDismiss: presses.decline) {
                if let question {
                    Asking(
                        consequence: question.consequence,
                        yes: question.yes,
                        no: question.no,
                        onYes: presses.agree,
                        onNo: presses.decline
                    )
                }
            }
    }
}

struct Asking: View {
    let consequence: String
    let yes: String
    let no: String
    let onYes: () -> Void
    let onNo: () -> Void

    var body: some View {
        if !consequence.isEmpty {
            Quiet(consequence)
        }

        Beside {
            PressButton(label: no, fillsItsRoom: true, onPress: onNo)
            PressButton(label: yes, look: .primary, fillsItsRoom: true, onPress: onYes)
        }
    }
}
