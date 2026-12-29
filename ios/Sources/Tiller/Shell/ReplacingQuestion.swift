import SwiftUI
import TillerPhone

struct ReplacingQuestion: View {
    let transfers: Transfers

    var body: some View {
        let question = transfers.question

        Color.clear
            .allowsHitTesting(false)
            .sheetBelowTheHeader(
                question?.title ?? "",
                isShown: question != nil,
                onDismiss: { transfers.answer(isAgreed: false) }
            ) {
                if let question {
                    Asking(
                        consequence: question.consequence,
                        yes: question.yes,
                        no: question.no,
                        onYes: { transfers.answer(isAgreed: true) },
                        onNo: { transfers.answer(isAgreed: false) }
                    )
                }
            }
    }
}
