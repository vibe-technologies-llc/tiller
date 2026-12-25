import SwiftUI
import TillerMobile
import TillerPhone

@MainActor
struct Typing {
    let typed: Binding<TypedFields>
    let redraw: @MainActor @Sendable () -> Void

    func text(
        _ key: String,
        isSecret: Bool = false,
        get: @escaping @MainActor @Sendable () -> String,
        set: @escaping @MainActor @Sendable (String) -> Void
    ) -> Binding<String> {
        Binding(
            get: get,
            set: {
                typed.wrappedValue.keep($0, as: key, isSecret: isSecret)
                set($0)
                redraw()
            }
        )
    }

    func chose(_ key: String, _ value: String) {
        typed.wrappedValue.keep(value, as: key, isSecret: false)
        redraw()
    }
}

struct FormScreen<Form: AnyObject, Content: View>: View {
    private let line: Line
    private let make: () -> Form?
    private let replay: (Form, [String: String]) -> Void
    private let isKept: (Form) -> Bool
    private let onDone: () -> Void
    private let content: (Form, Typing, @escaping () -> Void) -> Content

    @SceneStorage private var typed: TypedFields
    @State private var form: Form?
    @State private var turn = 0

    init(
        line: Line,
        name: String,
        make: @escaping () -> Form?,
        replay: @escaping (Form, [String: String]) -> Void,
        isKept: @escaping (Form) -> Bool,
        onDone: @escaping () -> Void,
        @ViewBuilder content: @escaping (Form, Typing, @escaping () -> Void) -> Content
    ) {
        self.line = line
        self.make = make
        self.replay = replay
        self.isKept = isKept
        self.onDone = onDone
        self.content = content
        _typed = SceneStorage(wrappedValue: TypedFields(), "settings.typed.\(line.saved.id).\(name)")
    }

    var body: some View {
        let _ = line.showing.heard
        let _ = turn

        VStack(alignment: .leading, spacing: 12) {
            if let form {
                content(form, Typing(typed: $typed) { turn += 1 }, finish)
            } else {
                Quiet("This is being read.")
                PressButton(label: "Cancel", onPress: finish)
            }
        }
        .onChange(of: line.showing.heard, initial: true) { open() }
        .onChange(of: form.map(isKept) ?? false) { _, kept in
            if kept {
                finish()
            }
        }
    }

    private func open() {
        if form == nil, let made = make() {
            replay(made, typed.fields)
            form = made
        }
    }

    private func finish() {
        typed = TypedFields()
        onDone()
    }
}
