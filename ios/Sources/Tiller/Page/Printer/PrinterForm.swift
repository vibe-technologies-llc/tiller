import SwiftUI
import TillerMobile
import TillerPhone

struct PrinterForm: View {
    let desk: Desk
    let printer: SavedPrinter?
    let onGivenUp: () -> Void
    let onDone: () -> Void

    @SceneStorage("printers.form.address") private var address: String?
    @SceneStorage("printers.form.name") private var name: String?
    @SceneStorage("printers.form.authority") private var authority: String?
    @State private var misfit: String?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Text(printer?.name ?? "Add a printer").font(.pageTitle).accessibilityAddTraits(.isHeader)

                Field(
                    label: "Address",
                    text: Binding(get: { address ?? printer?.address ?? "" }, set: { address = $0 }),
                    example: "voron.local",
                    problem: misfit,
                    keyboard: .URL,
                    enter: .next
                )
                .onChange(of: address) { misfit = nil }
                Quiet(
                    "A name or an IP address, with the port if it is not 7125: voron.local or 192.168.1.20:7130. "
                        + "Behind a proxy, the whole address, such as https://prints.example/voron."
                )

                Field(
                    label: "Name",
                    text: Binding(get: { name ?? printer?.name ?? "" }, set: { name = $0 }),
                    keyboard: .default,
                    onEnter: enter
                )
                Quiet("Left empty, its address is its name.")

                Authority(chosen: authorityNow) { authority = $0 }

                Flow {
                    PressButton(label: "Cancel", onPress: giveUp)
                    PressButton(label: printer == nil ? "Add" : "Save", look: .primary, onPress: enter)
                }
            }
            .padding(16)
        }
        .scrollDismissesKeyboard(.interactively)
    }

    private var authorityNow: String? {
        let text = authority ?? printer?.authority ?? ""

        return text.isEmpty ? nil : text
    }

    private func enter() {
        do {
            let read = try readAddress(text: address ?? printer?.address ?? "")
            let named = try nameOf(typed: name ?? printer?.name ?? "", address: read)

            if var printer {
                printer.name = named
                printer.address = read
                printer.authority = authorityNow
                desk.change(printer)
            } else {
                desk.add(name: named, address: read, authority: authorityNow)
            }

            forget()
            onDone()
        } catch {
            misfit = (error as? MobileError)?.words ?? error.localizedDescription
        }
    }

    private func giveUp() {
        forget()
        onGivenUp()
    }

    private func forget() {
        address = nil
        name = nil
        authority = nil
    }
}
