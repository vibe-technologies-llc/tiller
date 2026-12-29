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
            SignInPage(line: line)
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
        case .dashboard: DashboardPage(line: line, isWide: isWide, onView: onView)
        case .files: FilesPage(desk: desk, line: line, onView: onView)
        case .queue: QueuePage(line: line)
        case .history: HistoryPage(line: line, onView: onView)
        case .console: ConsolePage(line: line)
        case .cameras: CamerasPage(line: line)
        case .timelapse: TimelapsePage(line: line)
        case .lights: LightsPage(line: line)
        case .bedMesh: MeshPage(line: line)
        case .viewer: ViewerPage(line: line)
        case .machine: MachinePage(line: line)
        case .settings: SettingsPage(desk: desk, line: line)
        }
    }
}

private struct SignInPage: View {
    let line: Line

    @State private var way = 0
    @State private var username = ""
    @State private var password = ""
    @State private var apiKey = ""
    @State private var source = ""
    @State private var problem: String?

    var body: some View {
        let signIn = line.showing.signIn

        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Panel(title: signIn.headline) {
                    Quiet(signIn.words)
                    if let unprotected = signIn.unprotected { Quiet(unprotected) }
                    if let refused = signIn.refused { Quiet(refused) }
                    if let trouble = line.troubleOfSignIn { Quiet(trouble) }

                    Choice(label: signIn.way, names: signIn.ways, chosen: way) { way = $0; problem = nil }

                    if way == 0 {
                        Field(
                            label: signIn.apiKey,
                            text: $apiKey,
                            problem: problem,
                            isSecret: true,
                            onEnter: submit,
                            contentType: .password
                        )
                    } else {
                        Field(label: signIn.username, text: $username, problem: problem, contentType: .username)
                        Field(
                            label: signIn.password,
                            text: $password,
                            isSecret: true,
                            onEnter: submit,
                            contentType: .password
                        )

                        if !signIn.sources.isEmpty {
                            Choice(
                                label: signIn.source,
                                names: signIn.sources,
                                chosen: signIn.sources.firstIndex(of: source) ?? 0
                            ) {
                                source = signIn.sources[$0]
                            }
                        }
                    }

                    Flow {
                        PressButton(label: signIn.signIn, look: .primary, onPress: submit)
                    }
                }
            }
            .padding(16)
        }
    }

    private func submit() {
        do {
            if way == 0 {
                try line.printer.signInWithApiKey(key: apiKey)
            } else {
                try line.printer.signIn(
                    name: username,
                    password: password,
                    source: source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : source
                )
            }
            problem = nil
        } catch {
            problem = (error as? MobileError)?.words ?? error.localizedDescription
        }

        password = ""
        apiKey = ""
    }
}
