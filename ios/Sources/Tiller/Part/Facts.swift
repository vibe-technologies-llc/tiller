import SwiftUI
import TillerMobile

struct Facts: View {
    let facts: [ShownFact]

    @Environment(\.paint) private var paint
    @Environment(\.dynamicTypeSize) private var size

    var body: some View {
        let column = GridItem(.flexible(), spacing: 12, alignment: .topLeading)

        LazyVGrid(
            columns: Array(repeating: column, count: size.isAccessibilitySize ? 1 : 2),
            alignment: .leading,
            spacing: 14
        ) {
            ForEach(facts, id: \.label) { fact in
                VStack(alignment: .leading, spacing: 2) {
                    Text(fact.label).font(.label).foregroundStyle(paint.muted)
                    Text(fact.value).font(.figures)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
