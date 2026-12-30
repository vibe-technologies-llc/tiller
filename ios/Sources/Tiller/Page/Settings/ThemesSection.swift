import SwiftUI
import TillerMobile
import TillerPhone

struct ThemesSection: View {
    let desk: Desk
    let line: Line

    @SceneStorage private var editing: String?

    @Environment(SystemStyle.self) private var system

    init(desk: Desk, line: Line) {
        self.desk = desk
        self.line = line
        _editing = SceneStorage("settings.theme.\(line.saved.id)")
    }

    var body: some View {
        if let editing {
            ThemeEditor(line: line, editing: editing) { self.editing = nil }
                .id(editing)
        } else {
            list
        }
    }

    @ViewBuilder
    private var list: some View {
        let _ = desk.lookChanged

        let choices = desk.look.choices()
        let chosen = choices.firstIndex(where: \.isOn) ?? 0

        Choice(label: desk.look.title(), names: choices.map(\.label), chosen: chosen) {
            desk.choose(look: $0, isDarkAround: system.isDark)
        }

        if choices.indices.contains(chosen) {
            Quiet(choices[chosen].words)
        }

        DeviceThemes(desk: desk, line: line) { theme in
            if let kept = line.showing.settings.themes.first(where: { $0.id == theme.id }) {
                Flow {
                    PressButton(label: kept.copyLabel, look: .bare, spoken: "\(kept.copyLabel) \(kept.name)") {
                        editing = ThemeEditor.copying(kept.id)
                    }

                    if let change = kept.changeLabel {
                        PressButton(label: change, look: .bare, spoken: "\(change) \(kept.name)") {
                            editing = ThemeEditor.changing(kept.id)
                        }
                    }

                    if let delete = kept.delete {
                        ActionButton(
                            button: delete,
                            presses: line.presses,
                            look: .danger,
                            spoken: "\(delete.label) \(kept.name)"
                        )
                    }
                }
                .padding(.leading, 52)
            }
        }
    }
}
