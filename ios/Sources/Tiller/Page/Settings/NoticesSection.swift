import SwiftUI
import TillerMobile
import TillerPhone

struct NoticesSection: View {
    private static let new = "new"

    let line: Line

    @SceneStorage private var editing: String?
    @State private var forgotten = 0

    @Environment(\.scenePhase) private var phase

    init(line: Line) {
        self.line = line
        _editing = SceneStorage("settings.receiver.\(line.saved.id)")
    }

    var body: some View {
        let _ = line.showing.heard
        let _ = forgotten
        let code = line.printer.receiverCode()

        VStack(alignment: .leading, spacing: 16) {
            if let editing {
                ReceiverScreen(line: line, id: editing == Self.new ? nil : editing) { self.editing = nil }
                    .id(editing)
            } else {
                list
            }
        }
        .onAppear { line.ask { $0.readReceivers() } }
        .onDisappear(perform: forget)
        .onChange(of: phase) {
            if phase != .active {
                forget()
            }
        }
        .sheetBelowTheHeader(code?.title ?? "", isShown: code != nil, onDismiss: forget) {
            if let code {
                CodeSheet(code: code, line: line, onClose: forget)
            }
        }
    }

    @ViewBuilder
    private var list: some View {
        if let card = line.showing.receivers {
            Quiet(card.about)

            if let problem = card.problem {
                Quiet(problem)
                PressButton(label: card.tryAgainLabel) { line.ask { $0.readReceiversAgain() } }
            }

            if let nothing = card.nothing {
                Text(nothing)
            }

            ForEach(card.rows, id: \.id) { receiver in
                ReceiverRow(receiver: receiver, line: line) { editing = receiver.id }
                Rule()
            }

            if card.nothing != nil {
                ActionButton(button: card.setUp, presses: line.presses, look: .primary)
            }

            PressButton(label: card.anotherLabel, refused: card.setUp.refused) {
                if card.setUp.refused == nil {
                    editing = Self.new
                }
            }

            if let refused = card.setUp.refused {
                Quiet(refused)
            }
        } else {
            Quiet("Who is told about prints is asked of the printer.")
        }
    }

    private func forget() {
        line.forgetTheCode { forgotten += 1 }
    }
}

private struct ReceiverRow: View {
    let receiver: ShownReceiver
    let line: Line
    let onChange: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(receiver.name)
            Quiet("\(receiver.service), \(receiver.leadsTo)")

            if !receiver.words.isEmpty {
                Quiet(receiver.words)
            }

            HeldSwitch(
                name: "Tell \(receiver.name)",
                isOn: receiver.isOn,
                button: receiver.switch,
                presses: line.presses
            )

            Flow {
                ActionButton(button: receiver.test, presses: line.presses, spoken: "Send a test to \(receiver.name)")
                PressButton(label: receiver.changeLabel, spoken: "\(receiver.changeLabel) \(receiver.name)") {
                    onChange()
                }
                ActionButton(
                    button: receiver.remove,
                    presses: line.presses,
                    look: .danger,
                    spoken: "\(receiver.remove.label) \(receiver.name)"
                )
            }

            if let tested = receiver.tested {
                Tested(tested: tested)
            }
        }
    }
}

private struct Tested: View {
    let tested: ShownReceiverTest

    @Environment(\.paint) private var paint

    var body: some View {
        Text(tested.words)
            .font(.quiet)
            .foregroundStyle(tested.isTrouble ? paint.danger : paint.muted)
    }
}

private struct CodeSheet: View {
    let code: ShownReceiverCode
    let line: Line
    let onClose: () -> Void

    @State private var isAndroid = false
    @State private var isCopied = false
    @Environment(\.openURL) private var openURL

    var body: some View {
        let phone = isAndroid ? code.android : code.iphone

        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                Quiet(code.install)

                Choice(label: code.phoneLabel, names: [code.android.name, code.iphone.name], chosen: isAndroid ? 0 : 1) {
                    isAndroid = $0 == 0
                }

                Quiet(phone.words)

                if let picture = phone.picture {
                    QrPicture(code: picture, spoken: code.pictureSpoken)
                }

                Text(code.address)
                    .font(.smallFigures)
                    .privacySensitive()
                    .accessibilityLabel("\(code.addressLabel): \(code.address)")

                Flow {
                    PressButton(label: code.openLabel) {
                        if let url = URL(string: phone.opens) {
                            openURL(url)
                        }
                    }
                    PressButton(label: isCopied ? code.copiedLabel : code.copyLabel) {
                        Clipboard.copyForAMoment(code.address)
                        isCopied = true
                    }
                }

                if let own = code.ownServer {
                    Quiet(own)
                }

                ForEach(code.warnings, id: \.self) { Quiet($0) }

                if let test = code.test {
                    ActionButton(button: test, presses: line.presses)
                }

                if let tested = code.tested {
                    Tested(tested: tested)
                }

                Quiet(code.onlyNow)
                PressButton(label: code.closeLabel, look: .primary, fillsItsRoom: true, onPress: onClose)
            }
        }
        .frame(maxHeight: 420)
    }
}

private struct QrPicture: View {
    private static let quiet = 4

    let code: ShownQrCode
    let spoken: String

    var body: some View {
        let side = Int(code.side)

        Canvas { context, size in
            let module = min(size.width, size.height) / CGFloat(side + 2 * Self.quiet)
            var dark = Path()

            for index in code.dark.indices where code.dark[index] {
                dark.addRect(
                    CGRect(
                        x: CGFloat(index % side + Self.quiet) * module,
                        y: CGFloat(index / side + Self.quiet) * module,
                        width: module,
                        height: module
                    )
                )
            }

            context.fill(Path(CGRect(origin: .zero, size: size)), with: .color(.white))
            context.fill(dark, with: .color(.black))
        }
        .aspectRatio(1, contentMode: .fit)
        .frame(maxWidth: 240)
        .frame(maxWidth: .infinity)
        .privacySensitive()
        .accessibilityElement()
        .accessibilityLabel(spoken)
    }
}
