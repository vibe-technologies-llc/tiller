import SwiftUI
import TillerMobile
import TillerPhone

struct ConsolePage: View {
    let line: Line

    @Environment(\.paint) private var paint

    var body: some View {
        let console = line.showing.console
        let shape = RoundedRectangle(cornerRadius: 8)

        VStack(spacing: 8) {
            ZStack {
                paint.panel

                if let blank = console.blank {
                    ScrollView { Empty(glyph: .console, title: blank.title, words: blank.words) }
                } else {
                    ConsoleLines(lines: console.lines)
                }
            }
            .clipShape(shape)
            .overlay { shape.strokeBorder(paint.border) }

            CommandLine(line: line, refused: console.refused)
        }
        .padding(12)
    }
}

private struct ConsoleLines: View {
    private static let end = "end"

    let lines: [ShownLine]

    @State private var isAtTheEnd = true

    var body: some View {
        ScrollViewReader { list in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 4) {
                    ForEach(lines, id: \.id) { LineOfTheConsole(line: $0) }

                    Color.clear
                        .frame(height: 1)
                        .id(Self.end)
                        .onAppear { isAtTheEnd = true }
                        .onDisappear { isAtTheEnd = false }
                        .accessibilityHidden(true)
                }
                .padding(12)
                .textSelection(.enabled)
            }
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: lines.last?.id) {
                if isAtTheEnd {
                    list.scrollTo(Self.end, anchor: .bottom)
                }
            }
            .overlay(alignment: .bottom) {
                if !isAtTheEnd {
                    PressButton(label: "Newest lines", look: .primary) {
                        list.scrollTo(Self.end, anchor: .bottom)
                    }
                    .padding(8)
                }
            }
        }
    }
}

private struct LineOfTheConsole: View {
    let line: ShownLine

    @Environment(\.paint) private var paint

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Text(line.time).foregroundStyle(paint.muted)
            Text(mark + line.text).foregroundStyle(paint.of(line.ink))
        }
        .font(.smallFigures)
        .accessibilityElement(children: .combine)
    }

    private var mark: String {
        switch line.kind {
        case .command: "> "
        case .error: "!! "
        case .response, .echo: ""
        }
    }
}

private struct CommandLine: View {
    let line: Line
    let refused: String?

    @SceneStorage private var typed: String
    @FocusState private var isTyping: Bool

    init(line: Line, refused: String?) {
        self.line = line
        self.refused = refused
        _typed = SceneStorage(wrappedValue: "", "console.typed.\(line.saved.id)")
    }

    var body: some View {
        HStack(alignment: .bottom, spacing: 8) {
            Field(label: "G-code or a macro", text: $typed, font: .figures, enter: .send) {
                send()
                isTyping = true
            }
            .focused($isTyping)

            PressButton(label: "Send", look: .primary, refused: refused, onPress: send)
        }
    }

    private func send() {
        let sent = typed

        if !sent.allSatisfy(\.isWhitespace) {
            line.send(sent) { answer in
                if answer == .sent && typed == sent {
                    typed = ""
                }
            }
        }
    }
}
