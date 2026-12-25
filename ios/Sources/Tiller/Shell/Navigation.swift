import SwiftUI
import TillerPhone

struct Navigation: View {
    @Binding var page: PageHere
    let isBeside: Bool

    @Environment(\.paint) private var paint

    var body: some View {
        let layout = isBeside ? AnyLayout(VStackLayout(spacing: 4)) : AnyLayout(HStackLayout(spacing: 0))

        layout {
            ForEach(PageHere.titles, id: \.page) { page, title in
                Button {
                    self.page = page
                } label: {
                    VStack(spacing: 2) {
                        GlyphView(Glyph(of: page)).font(.title3)
                        Text(title).font(.label).lineLimit(1).minimumScaleFactor(0.7)
                    }
                    .frame(minWidth: 72, maxWidth: isBeside ? 96 : .infinity, minHeight: 50)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .foregroundStyle(page == self.page ? paint.accent : paint.muted)
                .accessibilityAddTraits(page == self.page ? .isSelected : [])
            }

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
    }
}
