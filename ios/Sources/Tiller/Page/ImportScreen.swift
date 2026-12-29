import SwiftUI
import TillerMobile
import TillerPhone

struct ImportScreen: View {
    let line: Line
    let form: PrinterPrintImport
    let onDone: () -> Void

    @State private var turn = 0

    var body: some View {
        let _ = line.showing.heard
        let _ = turn
        let shown = form.shown()

        if let came = shown.came {
            ForEach(came.indices, id: \.self) { Text(came[$0]) }
            PressButton(label: shown.closeLabel, look: .primary, fillsItsRoom: true, onPress: onDone)
        } else {
            fields(shown)
        }
    }

    @ViewBuilder
    private func fields(_ shown: ShownPrintImport) -> some View {
        Quiet(shown.about)

        Field(
            label: shown.addressLabel,
            text: typed(get: { form.address() }, set: { form.typeAddress(text: $0) }),
            example: shown.addressExample,
            problem: shown.problem,
            keyboard: .URL,
            enter: .go,
            onEnter: send
        )
        Quiet(shown.addressHelp)

        Field(
            label: shown.apiKeyLabel,
            text: typed(get: { form.apiKey() }, set: { form.typeApiKey(text: $0) }),
            isSecret: true,
            enter: .go,
            onEnter: send
        )
        Quiet(shown.apiKeyHelp)

        if shown.isWaiting {
            ProgressView().frame(maxWidth: .infinity)
        }

        Flow {
            PressButton(label: shown.backLabel, onPress: onDone)
            PressButton(label: shown.sendLabel, look: .primary, onPress: send)
        }
    }

    private func typed(get: @escaping @MainActor @Sendable () -> String, set: @escaping @MainActor @Sendable (String) -> Void)
        -> Binding<String>
    {
        Binding(
            get: get,
            set: {
                set($0)
                turn += 1
            }
        )
    }

    private func send() {
        line.save(
            { [form] in
                form.send()
                return nil
            },
            answered: { turn += 1 }
        )
    }
}
