import SwiftUI
import TillerMobile
import TillerPhone

struct OpenPage: View {
    let page: PageHere
    let line: Line
    let isWide: Bool

    var body: some View {
        if line.showing.signIn.isAsked {
            AskedForAKey(line: line)
        } else {
            switch page {
            case .dashboard: DashboardPage(line: line, isWide: isWide)
            case .files: FilesPage(line: line)
            case .console: ConsolePage(line: line)
            case .cameras: CamerasPage(line: line)
            }
        }
    }
}

private struct AskedForAKey: View {
    let line: Line

    @Environment(\.openURL) private var openURL

    var body: some View {
        let signIn = line.showing.signIn

        ScrollView {
            Empty(
                glyph: .key,
                title: signIn.headline,
                words: "\(signIn.words) This app cannot sign in yet. The printer's website can, in the browser of this phone."
            ) {
                PressButton(label: "Open it in the browser", onPress: openTheWebsite)
            }
        }
    }

    private func openTheWebsite() {
        if let website = URL(string: line.printer.urlOf(place: ShownAddress(address: "/", isAtThePrinter: true))) {
            openURL(website)
        }
    }
}
