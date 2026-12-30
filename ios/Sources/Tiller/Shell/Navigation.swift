import SwiftUI
import TillerPhone

struct Navigation: View {
    @Binding var place: PlaceHere

    @Environment(\.paint) private var paint

    var body: some View {
        VStack(spacing: 4) {
            ForEach(PageHere.inTheBar, id: \.page) { page, title in
                Entry(glyph: Glyph(of: page), title: title, isSelected: place.tab == .page(page)) {
                    place.choose(.page(page))
                }
            }

            Entry(glyph: .more, title: "More", isSelected: place.tab == .more) { place.choose(.more) }
            Spacer(minLength: 0)
        }
        .padding(8)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .background { paint.panel.ignoresSafeArea() }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isTabBar)
    }
}

private struct Entry: View {
    let glyph: Glyph
    let title: String
    let isSelected: Bool
    let onChoose: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        Button(action: onChoose) {
            VStack(spacing: 4) {
                GlyphView(glyph).font(.title3).foregroundStyle(isSelected ? paint.accent : paint.muted)
                Text(title)
                    .font(.label)
                    .foregroundStyle(isSelected ? paint.text : paint.muted)
                    .lineLimit(1)
                    .minimumScaleFactor(0.7)
            }
            .frame(width: 80)
            .frame(minHeight: 56)
            .background(isSelected ? paint.hover : .clear, in: .inside)
            .contentShape(.inside)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
