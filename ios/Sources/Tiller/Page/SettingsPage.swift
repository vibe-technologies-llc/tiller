import SwiftUI
import TillerPhone

enum SettingsSection: String, CaseIterable {
    case themes
    case checks
    case notices
    case presets
    case units
    case prices
    case spools
    case users
    case arranging

    var title: String {
        switch self {
        case .themes: "Themes"
        case .checks: "Checks"
        case .notices: "Notices"
        case .presets: "Temperature presets"
        case .units: "Units"
        case .prices: "Prices"
        case .spools: "Spools"
        case .users: "Users and API key"
        case .arranging: "Arrange the dashboard"
        }
    }
}

struct SettingsPage: View {
    let desk: Desk
    let line: Line
    let to: String
    let onBack: () -> Void

    @SceneStorage private var open: SettingsSection?

    init(desk: Desk, line: Line, to: String, onBack: @escaping () -> Void) {
        self.desk = desk
        self.line = line
        self.to = to
        self.onBack = onBack
        _open = SceneStorage("settings.section.\(line.saved.id)")
    }

    var body: some View {
        if let open {
            VStack(alignment: .leading, spacing: 0) {
                WayBack(title: open.title, to: PageHere.settings.title) { self.open = nil }

                ScrollView {
                    VStack(alignment: .leading, spacing: 16) { content(of: open) }
                        .padding(16)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .scrollDismissesKeyboard(.interactively)
            }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                WayBack(title: PageHere.settings.title, to: to, onBack: onBack)
                sections
            }
        }
    }

    private var sections: some View {
        ScrollView {
            Card(gap: 0) {
                ForEach(SettingsSection.allCases, id: \.self) { section in
                    OpenRow(onOpen: { open = section }) { Text(section.title) }
                }
            }
            .padding(16)
        }
    }

    @ViewBuilder
    private func content(of section: SettingsSection) -> some View {
        switch section {
        case .themes: ThemesSection(desk: desk, line: line)
        case .checks: ChecksSection(line: line)
        case .notices: NoticesSection(line: line)
        case .presets: PresetsSection(line: line)
        case .units: UnitsSection(line: line)
        case .prices: PricesSection(line: line)
        case .spools: SpoolsSection(line: line)
        case .users: UsersSection(line: line)
        case .arranging: ArrangingSection(line: line)
        }
    }
}
