import SwiftUI
import TillerPhone

struct PrintersPage: View {
    private static let aNewOne = ""

    let desk: Desk
    let onOpened: () -> Void

    @SceneStorage("printers.form") private var form: String?
    @State private var removing: SavedPrinter?

    var body: some View {
        if let form {
            PrinterForm(desk: desk, printer: desk.kept.printers.first { $0.id == form }) {
                self.form = nil
            } onDone: {
                self.form = nil
                onOpened()
            }
            .id(form)
        } else {
            list
        }
    }

    private var list: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text("All printers").font(.pageTitle).accessibilityAddTraits(.isHeader)
                WhatIsWrong(desk: desk)

                if desk.kept.printers.count > 1, let line = desk.line {
                    Quiet("The stop at the top stops \(line.printer.name()) only.")
                }

                ForEach(desk.kept.printers) { printer in
                    SavedCard(
                        printer: printer,
                        isOpen: printer.id == desk.line?.saved.id,
                        onOpen: { open(printer) },
                        onChange: { form = printer.id },
                        onRemove: { removing = printer }
                    )
                }

                if desk.kept.printers.isEmpty {
                    Empty(
                        glyph: .printer,
                        title: "No printer yet",
                        words: "Type the address of its Moonraker or tillerd to add one."
                    )
                }

                if !desk.cannotBeRead {
                    PressButton(label: "Add a printer", look: .primary) { form = Self.aNewOne }
                }

                HowItLooks(desk: desk)
            }
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .sheetBelowTheHeader("Remove \(removing?.name ?? "")?", isShown: removing != nil, onDismiss: keepIt) {
            Asking(
                consequence: "This phone forgets it. Nothing changes at the printer, and it can be added again.",
                yes: "Remove",
                no: "Cancel",
                onYes: remove,
                onNo: keepIt
            )
        }
    }

    private func open(_ printer: SavedPrinter) {
        desk.open(printer)
        onOpened()
    }

    private func remove() {
        if let removing {
            desk.remove(removing)
        }

        removing = nil
    }

    private func keepIt() {
        removing = nil
    }
}

private struct WhatIsWrong: View {
    let desk: Desk

    private var troubles: [String] {
        [desk.troubleOfOpening, desk.line?.troubleOfSignIn, desk.line?.troubleOfConnecting].compactMap(\.self)
    }

    var body: some View {
        ForEach(troubles, id: \.self) { Quiet($0) }

        if desk.cannotBeRead {
            Panel(title: "The saved printers cannot be read") {
                Quiet(
                    "They were damaged or saved by a newer version of this app. Nothing is written over them. "
                        + "A new list can be started, and the old file is kept beside it."
                )
                PressButton(label: "Start a new list", onPress: desk.startANewList)
            }
        } else if desk.isNotSaved {
            Quiet("The printers could not be saved. What is changed now is gone once the app closes.")
        }
    }
}

private struct SavedCard: View {
    let printer: SavedPrinter
    let isOpen: Bool
    let onOpen: () -> Void
    let onChange: () -> Void
    let onRemove: () -> Void

    var body: some View {
        Panel(title: printer.name) {
            Quiet(printer.address)

            Flow {
                PressButton(
                    label: isOpen ? "Back to it" : "Open",
                    look: isOpen ? .plain : .primary,
                    spoken: "Open \(printer.name)",
                    onPress: onOpen
                )
                PressButton(label: "Change…", spoken: "Change \(printer.name)", onPress: onChange)
                PressButton(label: "Remove", look: .danger, spoken: "Remove \(printer.name)", onPress: onRemove)
            }
        }
    }
}

private struct HowItLooks: View {
    private static let one = 2

    let desk: Desk

    @Environment(SystemStyle.self) private var system

    var body: some View {
        _ = desk.lookChanged

        let choices = desk.look.choices()
        let chosen = choices.firstIndex(where: \.isOn)

        return VStack(alignment: .leading, spacing: 8) {
            Choice(label: desk.look.title(), names: choices.map(\.label), chosen: chosen ?? 0) {
                desk.choose(look: $0, isDarkAround: system.isDark)
            }

            if let chosen {
                Quiet(choices[chosen].words)
            }

            if chosen == Self.one, let line = desk.line {
                DeviceThemes(desk: desk, line: line)
            }
        }
    }
}
