import SwiftUI
import TillerMobile
import TillerPhone

struct OpenPage: View {
    let desk: Desk
    let page: PageHere
    let line: Line
    let isWide: Bool
    let before: PageHere
    let onBack: () -> Void
    let onView: () -> Void

    var body: some View {
        if line.showing.signIn.isAsked {
            AskedForAKey(line: line)
        } else {
            VStack(alignment: .leading, spacing: 0) {
                if !page.isInTheBar {
                    PressButton(label: "‹ \(before.title)", look: .bare, spoken: "Back to \(before.title)", onPress: onBack)
                        .padding(.horizontal, 4)
                }

                content.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }

    @ViewBuilder
    private var content: some View {
        switch page {
        case .dashboard: DashboardPage(line: line, isWide: isWide)
        case .files: FilesPage(line: line, onView: onView)
        case .queue: QueuePage(line: line)
        case .history: HistoryPage(line: line)
        case .console: ConsolePage(line: line)
        case .cameras: CamerasPage(line: line)
        case .timelapse: TimelapsePage(line: line)
        case .bedMesh: MeshPage(line: line)
        case .viewer: ViewerPage(line: line)
        case .machine: MachinePage(line: line)
        case .settings: SettingsPage(desk: desk, line: line)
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
