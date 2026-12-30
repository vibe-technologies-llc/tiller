import SwiftUI
import TillerPhone

struct Tabs<Content: View>: View {
    @Binding var place: PlaceHere
    let isBarShown: Bool
    @ViewBuilder let content: Content

    @Environment(\.paint) private var paint

    var body: some View {
        TabView(selection: Binding(get: { place.tab }, set: { place.choose($0) })) {
            ForEach(PageHere.inTheBar, id: \.page) { page, title in
                tab(.page(page), title: title, glyph: Glyph(of: page))
            }

            tab(.more, title: "More", glyph: .more)
        }
        .ignoresSafeArea(.container, edges: .bottom)
    }

    private func tab(_ tab: TabHere, title: String, glyph: Glyph) -> some View {
        ZStack {
            paint.ground.ignoresSafeArea()

            if tab == place.tab {
                content
            }
        }
        .toolbar(isBarShown ? .visible : .hidden, for: .tabBar)
        .tabItem { Label(title, systemImage: glyph.rawValue) }
        .tag(tab)
    }
}
