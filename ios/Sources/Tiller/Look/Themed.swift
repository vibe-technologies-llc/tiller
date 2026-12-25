import SwiftUI
import TillerPhone

struct Themed<Content: View>: View {
    let desk: Desk
    @ViewBuilder let content: Content

    @State private var system = SystemStyle()

    var body: some View {
        let paint = paintNow

        content
            .font(.words)
            .foregroundStyle(paint.text)
            .tint(paint.accent)
            .environment(\.paint, paint)
            .environment(system)
            .preferredColorScheme(paint.isDark ? .dark : .light)
            .onAppear(perform: system.follow)
    }

    private var paintNow: Paint {
        _ = desk.lookChanged

        return Paint(desk.look.palette(isDarkAround: system.isDark))
    }
}
