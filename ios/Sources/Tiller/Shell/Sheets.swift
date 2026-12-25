import SwiftUI

private struct Sheet: Identifiable {
    let id: String
    let title: String
    let onDismiss: () -> Void
    let content: AnyView
}

private struct SheetsKey: PreferenceKey {
    static var defaultValue: [Sheet] { [] }

    static func reduce(value: inout [Sheet], nextValue: () -> [Sheet]) {
        value += nextValue()
    }
}

private struct AreThereSheetsKey: PreferenceKey {
    static let defaultValue = false

    static func reduce(value: inout Bool, nextValue: () -> Bool) {
        value = nextValue() || value
    }
}

extension View {
    func sheetBelowTheHeader(
        _ title: String,
        isShown: Bool,
        onDismiss: @escaping () -> Void,
        @ViewBuilder content: () -> some View
    ) -> some View {
        let sheets =
            isShown ? [Sheet(id: title, title: title, onDismiss: onDismiss, content: AnyView(content()))] : []

        return background {
            Color.clear
                .preference(key: SheetsKey.self, value: sheets)
                .preference(key: AreThereSheetsKey.self, value: isShown)
        }
    }

    func withSheetsOverIt(@ViewBuilder andOver last: () -> some View = { EmptyView() }) -> some View {
        modifier(SheetsOverIt(last: last()))
    }
}

private struct SheetsOverIt<Last: View>: ViewModifier {
    let last: Last

    @State private var isCovered = false

    func body(content: Content) -> some View {
        ZStack {
            content.accessibilityHidden(isCovered)
            last
        }
        .onPreferenceChange(AreThereSheetsKey.self) { areThere in
            MainActor.assumeIsolated { isCovered = areThere }
        }
        .overlayPreferenceValue(SheetsKey.self) { sheets in
            ForEach(sheets) { SheetView(sheet: $0) }
        }
    }
}

private struct SheetView: View {
    private static let cramped: CGFloat = 160

    let sheet: Sheet

    @Environment(\.paint) private var paint

    var body: some View {
        GeometryReader { room in
            let isCramped = room.size.height < Self.cramped
            let shape = RoundedRectangle(cornerRadius: 8)

            ZStack(alignment: .bottom) {
                paint.ground.opacity(0.7)
                    .contentShape(.rect)
                    .onTapGesture(perform: sheet.onDismiss)
                    .accessibilityHidden(true)

                AsTallAsItsContent {
                    VStack(alignment: .leading, spacing: 12) {
                        if !isCramped {
                            Text(sheet.title).font(.heading).accessibilityAddTraits(.isHeader)
                        }

                        sheet.content
                    }
                    .padding(isCramped ? 8 : 16)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .background(paint.panel, in: shape)
                .overlay { shape.strokeBorder(paint.border) }
                .frame(maxWidth: 560)
                .padding(isCramped ? 0 : 12)
            }
            .frame(width: room.size.width, height: room.size.height, alignment: .bottom)
        }
        .accessibilityElement(children: .contain)
        .accessibilityAction(.escape, sheet.onDismiss)
        .onAppear { AccessibilityNotification.ScreenChanged().post() }
    }
}
