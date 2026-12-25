import SwiftUI
import TillerMobile
import TillerPhone

enum ButtonLook {
    case plain
    case primary
    case danger
    case bare
}

struct PressButton: View {
    let label: String
    var look = ButtonLook.plain
    var spoken: String?
    var refused: String?
    var fillsItsRoom = false
    let onPress: () -> Void

    var body: some View {
        Button(action: onPress) {
            Text(label)
                .lineLimit(3)
                .multilineTextAlignment(.center)
                .frame(maxWidth: fillsItsRoom ? .infinity : nil)
        }
        .buttonStyle(Pressable(look: look, isRefused: refused != nil))
        .accessibilityLabel(spoken ?? label)
        .accessibilityValue(refused ?? "")
    }
}

struct ActionButton: View {
    let button: ShownButton
    let presses: Presses
    var label: String?
    var look = ButtonLook.plain
    var spoken: String?
    var fillsItsRoom = false

    var body: some View {
        PressButton(
            label: label ?? button.label,
            look: look,
            spoken: spoken ?? button.label,
            refused: button.refused,
            fillsItsRoom: fillsItsRoom
        ) {
            presses.press(button.action)
        }
    }
}

struct GlyphButton: View {
    let glyph: Glyph
    let spoken: String
    let onPress: () -> Void

    var body: some View {
        Button(action: onPress) {
            Image(systemName: glyph.rawValue)
                .frame(minWidth: 44, minHeight: 44)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(spoken)
    }
}

private struct Pressable: ButtonStyle {
    let look: ButtonLook
    let isRefused: Bool

    @Environment(\.paint) private var paint

    func makeBody(configuration: Configuration) -> some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        configuration.label
            .foregroundStyle(ink)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .frame(minWidth: 44, minHeight: 44)
            .background(look == .primary ? paint.accent : .clear, in: shape)
            .overlay { shape.strokeBorder(edge) }
            .contentShape(shape)
            .opacity(isRefused ? 0.45 : configuration.isPressed ? 0.7 : 1)
    }

    private var ink: Color {
        switch look {
        case .plain: paint.text
        case .primary: paint.accentInk
        case .danger: paint.danger
        case .bare: paint.accent
        }
    }

    private var edge: Color {
        switch look {
        case .plain: paint.border
        case .danger: paint.danger
        case .primary, .bare: .clear
        }
    }
}
