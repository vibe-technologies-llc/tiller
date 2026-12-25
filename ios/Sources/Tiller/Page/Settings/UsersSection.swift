import SwiftUI
import TillerMobile
import TillerPhone

struct UsersSection: View {
    private static let add = "add"
    private static let password = "password"

    let line: Line

    @SceneStorage private var editing: String?

    init(line: Line) {
        self.line = line
        _editing = SceneStorage("settings.user.\(line.saved.id)")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if let editing {
                UserScreen(line: line, which: editing == Self.add ? .add : .password) { self.editing = nil }
                    .id(editing)
            } else {
                list
            }
        }
        .onAppear { line.ask { $0.readUsers() } }
    }

    @ViewBuilder
    private var list: some View {
        if let users = line.showing.users {
            Panel(title: users.title) {
                if let problem = users.problem {
                    Quiet(problem)
                }

                if let empty = users.empty {
                    Quiet(empty)
                }

                ForEach(users.rows, id: \.name) { user in
                    VStack(alignment: .leading, spacing: 4) {
                        Text(user.title)

                        if let created = user.created {
                            Quiet(created)
                        }

                        ActionButton(
                            button: user.remove,
                            presses: line.presses,
                            look: .danger,
                            spoken: "\(user.remove.label) \(user.name)"
                        )
                    }
                }

                entry(users.add, opens: Self.add)
                entry(users.changePassword, opens: Self.password)

                if let unprotected = users.unprotected {
                    Quiet(unprotected)
                }
            }

            ApiKeyPanel(line: line)
        } else {
            Quiet("This printer has told of no users. Logins are set up in tillerd, or in Moonraker.")
        }
    }

    @ViewBuilder
    private func entry(_ entry: ShownEntry, opens: String) -> some View {
        PressButton(label: entry.label, refused: entry.refused) {
            if entry.refused == nil {
                editing = opens
            }
        }

        if let refused = entry.refused {
            Quiet(refused)
        }
    }
}

private struct ApiKeyPanel: View {
    let line: Line

    @State private var holder: PrinterApiKey?
    @State private var turn = 0
    @State private var isCopied = false

    @Environment(\.scenePhase) private var phase

    var body: some View {
        let _ = line.showing.heard
        let _ = turn

        Panel(title: "API key") {
            if let holder {
                let shown = holder.shown()

                if let key = holder.revealed() {
                    Text(key)
                        .font(.figures)
                        .privacySensitive()
                        .textSelection(.disabled)

                    PressButton(label: isCopied ? shown.copiedLabel : shown.copyLabel) {
                        Clipboard.copyForAMoment(key)
                        isCopied = true
                    }
                }

                if shown.isWaiting {
                    Quiet("The key is being asked for.")
                }

                PressButton(label: shown.toggleLabel) {
                    if shown.isVisible {
                        hide()
                    } else {
                        line.save({ holder.show() }) { turn += 1 }
                    }
                }

                ActionButton(button: shown.renew, presses: line.presses)
            }
        }
        .onAppear {
            holder = holder ?? line.printer.apiKey()
        }
        .onDisappear(perform: hide)
        .onChange(of: phase) {
            if phase != .active {
                hide()
            }
        }
    }

    private func hide() {
        holder?.hide()
        isCopied = false
        turn += 1
    }
}

private struct UserScreen: View {
    let line: Line
    let which: PrinterUserForm
    let onDone: () -> Void

    var body: some View {
        FormScreen(
            line: line,
            name: "user.\(which == .add ? "add" : "password")",
            make: { line.printer.newUserForm(form: which) },
            replay: replay,
            isKept: { $0.shown().isKept },
            onDone: onDone
        ) { form, typing, finish in
            fields(of: form, shown: form.shown(), typing: typing, finish: finish)
        }
    }

    @ViewBuilder
    private func fields(
        of form: PrinterUsersForm,
        shown: ShownUserForm,
        typing: Typing,
        finish: @escaping () -> Void
    ) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)

        if let unprotected = shown.unprotected {
            Quiet(unprotected)
        }

        field(form, .first, label: shown.firstLabel, isSecret: shown.firstIsSecret, typing)
        field(form, .new, label: shown.newLabel, isSecret: true, typing)
        field(form, .again, label: shown.againLabel, isSecret: true, typing)

        if let stays = shown.stays {
            Quiet(stays)
        }

        FormButtons(
            back: shown.backLabel,
            save: shown.saveLabel,
            refused: shown.problem,
            isWaiting: shown.isWaiting,
            onBack: finish
        ) {
            line.save({ form.save() }, answered: typing.redraw)
        }
    }

    private func field(
        _ form: PrinterUsersForm,
        _ slot: PrinterUserText,
        label: String,
        isSecret: Bool,
        _ typing: Typing
    ) -> some View {
        Field(
            label: label,
            text: typing.text(
                "\(slot)",
                isSecret: isSecret,
                get: { form.text(slot: slot) },
                set: { form.typeText(slot: slot, text: $0) }
            ),
            isSecret: isSecret
        )
    }

    private func replay(_ form: PrinterUsersForm, _ typed: [String: String]) {
        if let name = typed["\(PrinterUserText.first)"] {
            form.typeText(slot: .first, text: name)
        }
    }
}
