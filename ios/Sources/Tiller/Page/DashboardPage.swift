import SwiftUI
import TillerMobile
import TillerPhone

struct DashboardPage: View {
    let line: Line
    let isWide: Bool
    let onView: () -> Void

    var body: some View {
        let dashboard = line.showing.dashboard

        ScrollView {
            SideBySide(inTheFirst: isWide ? dashboard.first.count : nil, gap: 16) {
                ForEach(dashboard.first + dashboard.second, id: \.card) { card in
                    VStack(spacing: 0) { TheCard(card: card, line: line, onView: onView) }
                }
            }
            .padding(16)
        }
        .scrollDismissesKeyboard(.interactively)
        .onAppear { line.ask { $0.readSpools() } }
    }
}

private struct TheCard: View {
    let card: ShownDashboardCard
    let line: Line
    let onView: () -> Void

    var body: some View {
        switch card.card {
        case .print: PrintCard(title: card.title, line: line, onView: onView)
        case .camera: CameraCard(title: card.title, line: line)
        case .extrudeAndTune: ExtrudeAndTuneCard(title: card.title, line: line)
        case .outputs: OutputsCard(title: card.title, line: line)
        case .lights: LightsCard(title: card.title, line: line)
        case .temperatures: TemperaturesCard(title: card.title, line: line)
        case .moves: MoveCard(title: card.title, line: line)
        case .macros: MacrosCard(title: card.title, line: line)
        case .spool: SpoolCard(line: line)
        }
    }
}
