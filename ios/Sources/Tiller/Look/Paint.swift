import SwiftUI
import TillerMobile

struct Paint {
    private let tokens: [String: Color]
    private let lines: [Color]

    let heights: [Color]
    let heightInk: Color

    let isDark: Bool
    let viewerColours: PrinterViewerColours

    init(_ palette: ShownPalette) {
        tokens = Dictionary(palette.tokens.map { ($0.name, Color(css: $0.colour)) }) { $1 }
        lines = palette.lines.map(Color.init(css:))
        heights = palette.heights.map(Color.init(css:))
        heightInk = Color(css: palette.heightInk)
        isDark = palette.isDark

        let named = Dictionary(palette.tokens.map { ($0.name, $0.colour) }) { $1 }

        viewerColours = PrinterViewerColours(
            panel: named["panel"] ?? "",
            border: named["border"] ?? "",
            muted: named["muted"] ?? "",
            text: named["text"] ?? ""
        )
    }

    var ground: Color { token("ground") }
    var panel: Color { token("panel") }
    var raised: Color { token("raised") }
    var hover: Color { token("hover") }
    var border: Color { token("border") }
    var text: Color { token("text") }
    var muted: Color { token("muted") }
    var accent: Color { token("accent") }
    var accentInk: Color { token("accent-ink") }
    var good: Color { token("good") }
    var warning: Color { token("warning") }
    var danger: Color { token("danger") }
    var heat: Color { token("heat") }

    func of(_ tone: ShownTone) -> Color {
        switch tone {
        case .quiet: muted
        case .good: good
        case .warning: warning
        case .danger: danger
        }
    }

    func of(_ ink: ShownInk) -> Color {
        switch ink {
        case .sent: accent
        case .said: text
        case .quiet: muted
        case .good: good
        case .warning: warning
        case .danger: danger
        }
    }

    func of(_ curve: ShownCurve) -> Color {
        lines.isEmpty ? text : lines[Int(curve.colour) % lines.count]
    }

    private func token(_ name: String) -> Color {
        tokens[name] ?? .primary
    }
}

extension Color {
    init(css: String) {
        let number = UInt32(css.dropFirst(), radix: 16) ?? 0
        let part = { (shift: UInt32) in Double(number >> shift & 0xff) / 255 }

        self.init(.sRGB, red: part(16), green: part(8), blue: part(0))
    }
}

private struct PaintKey: EnvironmentKey {
    static var defaultValue: Paint {
        Paint(ShownPalette(name: "", isDark: true, tokens: [], lines: [], heights: [], heightInk: ""))
    }
}

extension EnvironmentValues {
    var paint: Paint {
        get { self[PaintKey.self] }
        set { self[PaintKey.self] = newValue }
    }
}
