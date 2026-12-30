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
    var refused: String?
    let onPress: () -> Void

    var body: some View {
        Button(action: onPress) {
            Image(systemName: glyph.rawValue)
                .frame(minWidth: 44, minHeight: 44)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .opacity(refused == nil ? 1 : 0.35)
        .accessibilityLabel(spoken)
        .accessibilityValue(refused ?? "")
    }
}

private struct Pressable: ButtonStyle {
    let look: ButtonLook
    let isRefused: Bool

    @Environment(\.paint) private var paint

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(look == .primary && !isRefused ? .strongWords : .words)
            .foregroundStyle(ink)
            .padding(.horizontal, 16)
            .padding(.vertical, 6)
            .frame(minWidth: 44, minHeight: 44)
            .background(ground(isHeld: configuration.isPressed && !isRefused), in: .capsule)
            .contentShape(.capsule)
            .opacity(look == .primary && configuration.isPressed && !isRefused ? 0.8 : 1)
    }

    private var ink: Color {
        if isRefused {
            return paint.muted
        }

        return switch look {
        case .plain: paint.text
        case .primary: paint.accentInk
        case .danger: paint.danger
        case .bare: paint.accent
        }
    }

    private func ground(isHeld: Bool) -> Color {
        switch look {
        case .bare: isHeld ? paint.hover : .clear
        case .primary where !isRefused: paint.accent
        case .plain, .primary, .danger: isRefused ? paint.raised.opacity(0.5) : isHeld ? paint.hover : paint.raised
        }
    }
}
