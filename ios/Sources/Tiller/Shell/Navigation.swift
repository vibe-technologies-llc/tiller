import SwiftUI
import TillerMobile
import TillerPhone

struct Navigation: View {
    @Binding var page: PageHere
    let isBeside: Bool
    let line: Line

    @Environment(\.paint) private var paint
    @SceneStorage("shell.isChoosingAPage") private var isChoosing = false
    @State private var isSigningOut = false

    var body: some View {
        let layout = isBeside ? AnyLayout(VStackLayout(spacing: 4)) : AnyLayout(HStackLayout(spacing: 0))

        layout {
            ForEach(PageHere.inTheBar, id: \.page) { page, title in
                Place(glyph: Glyph(of: page), title: title, isSelected: page == self.page, isBeside: isBeside) {
                    self.page = page
                }
            }

            Place(glyph: .more, title: "More", isSelected: !page.isInTheBar, isBeside: isBeside) { isChoosing = true }

            if isBeside {
                Spacer(minLength: 0)
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .background(paint.panel)
        .overlay(alignment: isBeside ? .trailing : .top) {
            paint.border.frame(width: isBeside ? 1 : nil, height: isBeside ? nil : 1)
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isTabBar)
        .sheetBelowTheHeader("More", isShown: isChoosing, onDismiss: { isChoosing = false }) {
            VStack(alignment: .leading, spacing: 12) {
                line.showing.signIn.signedInWords.map(Quiet.init)

                if let signOut = line.showing.signIn.signOut {
                    PressButton(label: signOut.yes, look: .danger) {
                        isChoosing = false
                        isSigningOut = true
                    }
                }

                OtherPages(page: page, offered: line.showing.pages) {
                    page = $0
                    isChoosing = false
                }
            }
        }
        .sheetBelowTheHeader(
            line.showing.signIn.signOut?.title ?? "",
            isShown: isSigningOut && line.showing.signIn.signOut != nil,
            onDismiss: { isSigningOut = false }
        ) {
            if let signOut = line.showing.signIn.signOut {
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

private struct Place: View {
    let glyph: Glyph
    let title: String
    let isSelected: Bool
    let isBeside: Bool
    let onChoose: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        Button(action: onChoose) {
            VStack(spacing: 2) {
                GlyphView(glyph).font(.title3)
                Text(title).font(.label).lineLimit(1).minimumScaleFactor(0.7)
            }
            .frame(minWidth: isBeside ? 72 : 44, maxWidth: isBeside ? 96 : .infinity, minHeight: 50)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .foregroundStyle(isSelected ? paint.accent : paint.muted)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

private struct OtherPages: View {
    let page: PageHere
    let offered: [ShownPage]
    let onChoose: (PageHere) -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        VStack(spacing: 0) {
            ForEach(PageHere.beyondTheBar(offered: offered, open: page), id: \.page) { other, title in
                Button {
                    onChoose(other)
                } label: {
                    HStack(spacing: 12) {
                        GlyphView(Glyph(of: other)).frame(width: 28)
                        Text(title)
                        Spacer(minLength: 0)
                    }
                    .frame(minHeight: 44)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .foregroundStyle(other == page ? paint.accent : paint.text)
                .accessibilityAddTraits(other == page ? .isSelected : [])
            }
        }
    }
}
