import SwiftUI
import TillerMobile
import TillerPhone

struct DeviceThemes<Below: View>: View {
    let desk: Desk
    let line: Line
    @ViewBuilder let below: (ShownDeviceTheme) -> Below

    @Environment(SystemStyle.self) private var system

    var body: some View {
        _ = desk.lookChanged
        _ = line.showing.settings
        _ = line.showing.heard

        let themes = desk.look.themes(printer: line.printer, isDarkAround: system.isDark)

        return VStack(alignment: .leading, spacing: 12) {
            Quiet(themes.words)

            if let refused = themes.refused {
                Quiet(refused)
            }

            ForEach(themes.rows, id: \.id) { theme in
                VStack(alignment: .leading, spacing: 6) {
                    ThemeRowButton(theme: theme, refused: themes.refused) { desk.pick(theme: theme.id) }
                    below(theme)
                    Rule()
                }
            }
        }
    }
}

extension DeviceThemes where Below == EmptyView {
    init(desk: Desk, line: Line) {
        self.init(desk: desk, line: line) { _ in EmptyView() }
    }
}

private struct ThemeRowButton: View {
    let theme: ShownDeviceTheme
    let refused: String?
    let onPick: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        Button(action: onPick) {
            HStack(spacing: 12) {
                Swatches(tokens: theme.tokens)

                VStack(alignment: .leading, spacing: 2) {
                    Text(theme.name)
                    Quiet(theme.words)
                }
                .multilineTextAlignment(.leading)

                Spacer(minLength: 0)

                if theme.isPicked {
                    Image(systemName: "checkmark").foregroundStyle(paint.accent).accessibilityHidden(true)
                }
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(theme.spoken)
        .accessibilityValue(refused ?? "")
        .accessibilityAddTraits(theme.isPicked ? .isSelected : [])
    }
}

struct Swatches: View {
    let tokens: [ShownToken]

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)
        let shown = ["ground", "panel", "accent", "danger"].compactMap { name in
            tokens.first { $0.name == name }
        }

        HStack(spacing: 0) {
            ForEach(shown, id: \.name) { Color(css: $0.colour) }
        }
        .frame(width: 56, height: 24)
        .clipShape(shape)
        .overlay { shape.strokeBorder(paint.border) }
        .accessibilityHidden(true)
    }
}
