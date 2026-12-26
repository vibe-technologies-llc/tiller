import SwiftUI
import TillerMobile
import TillerPhone

struct ConsolePage: View {
    private static let cramped: CGFloat = 240
    private static let roomForLines: CGFloat = 96
    private static let roomForOneLine: CGFloat = 480

    let line: Line

    @State private var isFiltering = false

    var body: some View {
        let console = line.showing.console

        GeometryReader { room in
            let isCramped = room.size.height < Self.cramped
            let hasRoomForLines = room.size.height >= Self.roomForLines
            let isInTheLine = isCramped && room.size.width >= Self.roomForOneLine

            VStack(spacing: hasRoomForLines ? (isCramped ? 4 : 8) : 0) {
                if !isCramped {
                    FiltersButton(console: console) { isFiltering = true }
                        .frame(maxWidth: .infinity, alignment: .trailing)
                }

                LinesPanel(console: console)
                    .frame(height: hasRoomForLines ? nil : 0)
                    .opacity(hasRoomForLines ? 1 : 0)

                CommandLine(line: line, refused: console.refused, isCramped: isCramped, isInTheLine: isInTheLine)
            }
            .padding(.horizontal, isCramped ? 4 : 12)
            .padding(.vertical, hasRoomForLines ? (isCramped ? 4 : 12) : 0)
        }
        .sheetBelowTheHeader(console.filtersTitle, isShown: isFiltering, onDismiss: { isFiltering = false }) {
            FilterSwitches(line: line, filters: console.filters)
        }
    }
}

private struct FiltersButton: View {
    let console: ShownConsole
    let onPress: () -> Void

    var body: some View {
        let count = console.filters.count { $0.isOn }

        PressButton(
            label: count == 0 ? console.filtersTitle : "\(console.filtersTitle) (\(count))",
            look: count == 0 ? .plain : .primary,
            spoken: count == 0 ? console.filtersTitle : "\(console.filtersTitle), \(count) on",
            onPress: onPress
        )
    }
}

private struct FilterSwitches: View {
    let line: Line
    let filters: [ShownConsoleSwitch]

    var body: some View {
        ForEach(filters, id: \.filter) { filter in
            VStack(alignment: .leading, spacing: 0) {
                Toggle(
                    filter.label,
                    isOn: Binding(
                        get: { filter.isOn },
                        set: { line.printer.turnConsoleFilter(filter: filter.filter, isOn: $0) }
                    )
                )
                .frame(minHeight: 44)
                .accessibilityHint(filter.about ?? "")

                if let about = filter.about {
                    Quiet(about).accessibilityHidden(true)
                }
            }
        }
    }
}

private struct LinesPanel: View {
    let console: ShownConsole

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 8)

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

private struct Suggestions: View {
    let shown: ShownCommandLine
    let hasWords: Bool
    let onTake: (Int) -> Void

    var body: some View {
        ScrollViewReader { row in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(Array(shown.completions.enumerated()), id: \.offset) { index, completion in
                        Suggestion(
                            completion: completion,
                            isReached: index == shown.reached.map(Int.init),
                            hasWords: hasWords
                        ) {
                            onTake(index)
                        }
                        .id(index)
                    }
                }
            }
            .onChange(of: shown.reached) {
                row.scrollTo(shown.reached.map(Int.init) ?? 0)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(shown.spoken ?? shown.suggestionsLabel)
    }
}

private struct Suggestion: View {
    let completion: ShownCompletion
    let isReached: Bool
    let hasWords: Bool
    let onTake: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)

        Button(action: onTake) {
            VStack(alignment: .leading, spacing: 0) {
                (Text(completion.before)
                    + Text(completion.found).bold().foregroundColor(paint.accent)
                    + Text(completion.after))
                    .font(.figures)

                if hasWords && !completion.words.isEmpty {
                    Text(completion.words).font(.quiet).foregroundStyle(paint.muted)
                }
            }
            .lineLimit(1)
            .padding(.horizontal, 12)
            .padding(.vertical, 4)
            .frame(minWidth: 44, maxWidth: 320, minHeight: 44, alignment: .leading)
            .background(paint.raised, in: shape)
            .overlay { shape.strokeBorder(isReached ? paint.accent : paint.border) }
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isReached ? .isSelected : [])
    }
}

private struct CommandLine: View {
    let line: Line
    let refused: String?
    let isCramped: Bool
    let isInTheLine: Bool

    @SceneStorage private var typed: String
    @FocusState private var isTyping: Bool
    @State private var prompt: CommandPrompt?

    init(line: Line, refused: String?, isCramped: Bool, isInTheLine: Bool) {
        self.line = line
        self.refused = refused
        self.isCramped = isCramped
        self.isInTheLine = isInTheLine
        _typed = SceneStorage(wrappedValue: "", "console.typed.\(line.saved.id)")
    }

    var body: some View {
        VStack(spacing: isCramped ? 4 : 8) {
            if let prompt {
                if !isInTheLine && !prompt.shown.completions.isEmpty {
                    suggestions(of: prompt, hasWords: !isCramped)
                }

                row(of: prompt)
            }
        }
        .onAppear {
            if prompt == nil {
                prompt = CommandPrompt(line.printer.commandLine(), restored: typed)
            }
        }
        .onChange(of: typed) { prompt?.type(typed) }
        .onChange(of: prompt?.shown.spoken) {
            if let spoken = prompt?.shown.spoken {
                AccessibilityNotification.Announcement(spoken).post()
            }
        }
    }

    private func suggestions(of prompt: CommandPrompt, hasWords: Bool) -> some View {
        Suggestions(shown: prompt.shown, hasWords: hasWords) { typed = prompt.take($0) }
    }

    private func row(of prompt: CommandPrompt) -> some View {
        HStack(alignment: .bottom, spacing: 8) {
            HStack(spacing: 0) {
                GlyphButton(glyph: .up, spoken: "Older command") { typed = prompt.older() }
                GlyphButton(glyph: .down, spoken: "Newer command") { typed = prompt.newer() }
            }

            Field(
                label: prompt.shown.label,
                text: $typed,
                example: prompt.shown.placeholder,
                font: .figures,
                enter: .send
            ) {
                let script = prompt.enter()

                typed = prompt.shown.text
                deliver(script, through: prompt)
                isTyping = true
            }
            .focused($isTyping)

            if isInTheLine && !prompt.shown.completions.isEmpty {
                suggestions(of: prompt, hasWords: false)
            }

            PressButton(label: prompt.shown.sendLabel, look: .primary, refused: refused) {
                deliver(prompt.send(typed), through: prompt)
            }
        }
    }

    private func deliver(_ script: String?, through prompt: CommandPrompt) {
        guard let script else { return }

        let kept = typed

        line.send(script) { answer in
            if answer == .sent && typed == kept {
                prompt.sent()
                typed = prompt.shown.text
            }
        }
    }
}
