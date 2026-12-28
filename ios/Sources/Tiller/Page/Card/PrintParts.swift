import SwiftUI
import TillerMobile
import TillerPhone

struct PrintParts: View {
    let parts: ShownParts
    let presses: Presses

    @State private var isOpen = false
    @State private var inUse = PartsInUse()
    @AccessibilityFocusState private var focus: PartsFocus?

    var body: some View {
        DisclosureGroup(isExpanded: $isOpen) {
            VStack(alignment: .leading, spacing: 6) {
                Text(parts.heading).font(.heading).accessibilityAddTraits(.isHeader)

                ForEach(parts.rows, id: \.name) { row in
                    PartLine(row: row, focus: $focus) {
                        inUse.press(row.name)
                        presses.press(row.leaveOut.action)
                    }
                }
            }
            .padding(.top, 8)
        } label: {
            Text(parts.summary)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                .accessibilityFocused($focus, equals: .summary)
        }
        .onChange(of: isOpen) {
            inUse = PartsInUse()
            _ = inUse.isSummaryDue(after: parts.rows)
        }
        .onChange(of: focus) {
            inUse.focus(focus, among: parts.rows)
        }
        .onChange(of: presses.declined) {
            inUse.decline()
        }
        .onChange(of: PartsInUse.offered(by: parts.rows)) {
            if inUse.isSummaryDue(after: parts.rows) && isOpen {
                focus = .summary
            }
        }
    }
}

private struct PartLine: View {
    let row: ShownPart
    let focus: AccessibilityFocusState<PartsFocus?>.Binding
    let onLeaveOut: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        Beside {
            VStack(alignment: .leading, spacing: 2) {
                Text(row.name)
                    .fontWeight(row.isCurrent ? .semibold : .regular)
                    .strikethrough(row.isLeftOut)
                    .foregroundStyle(row.isLeftOut ? paint.muted : paint.text)
                    .fixedSize(horizontal: false, vertical: true)

                if let state = row.state {
                    Quiet(state)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)

            if !row.isLeftOut {
                PressButton(
                    label: row.leaveOut.label,
                    look: .bare,
                    spoken: row.spoken,
                    refused: row.leaveOut.refused,
                    onPress: onLeaveOut
                )
                .accessibilityFocused(focus, equals: .part(row.name))
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(row.isCurrent ? paint.raised : .clear, in: shape)
        .overlay { shape.strokeBorder(row.isCurrent ? paint.border : .clear) }
    }
}
