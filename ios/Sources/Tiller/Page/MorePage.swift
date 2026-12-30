import SwiftUI
import TillerMobile
import TillerPhone

struct MorePage: View {
    let line: Line
    let onOpen: (PageHere) -> Void

    @State private var isSigningOut = false

    var body: some View {
        let signIn = line.showing.signIn

        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text("More").font(.pageTitle).accessibilityAddTraits(.isHeader)

                Card(gap: 0) {
                    ForEach(PageHere.beyondTheBar(offered: line.showing.pages, open: nil), id: \.page) { page, title in
                        OpenRow(glyph: Glyph(of: page), onOpen: { onOpen(page) }) { Text(title) }
                    }
                }

                if signIn.signedInWords != nil || signIn.signOut != nil {
                    Card {
                        signIn.signedInWords.map(Quiet.init)

                        if let signOut = signIn.signOut {
                            PressButton(label: signOut.yes, look: .danger) { isSigningOut = true }
                        }
                    }
                }
            }
            .padding(16)
        }
        .sheetBelowTheHeader(
            signIn.signOut?.title ?? "",
            isShown: isSigningOut && signIn.signOut != nil,
            onDismiss: { isSigningOut = false }
        ) {
            if let signOut = signIn.signOut {
                Asking(
                    consequence: signOut.consequence,
                    yes: signOut.yes,
                    no: signOut.no,
                    onYes: signOutNow,
                    onNo: { isSigningOut = false }
                )
            }
        }
    }

    private func signOutNow() {
        line.ask { _ = $0.signOut() }
        isSigningOut = false
    }
}
