import SwiftUI
import TillerMobile
import TillerPhone

struct ReceiverScreen: View {
    private static let slots: [PrinterReceiverText] = [
        .name, .address, .token, .to, .shares, .from, .until, .opens,
    ]

    let line: Line
    let id: String?
    let onDone: () -> Void

    var body: some View {
        FormScreen(
            line: line,
            name: "receiver.\(id ?? "new")",
            make: { id.map { line.printer.changeReceiver(id: $0) } ?? line.printer.newReceiver() },
            replay: replay,
            isKept: { $0.shown().isKept },
            onDone: onDone
        ) { form, typing, finish in
            fields(of: form, shown: form.shown(), typing: typing, finish: finish)
        }
    }

    @ViewBuilder
    private func fields(
        of form: PrinterReceiverForm,
        shown: ShownReceiverForm,
        typing: Typing,
        finish: @escaping () -> Void
    ) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)

        if let services = shown.services {
            Quiet(shown.serviceLabel)

            Flow {
                ForEach(services.indices, id: \.self) { index in
                    PressButton(
                        label: services[index],
                        look: Int(shown.service) == index ? .primary : .plain,
                        spoken: "\(shown.serviceLabel): \(services[index])"
                    ) {
                        form.chooseService(service: UInt32(index))
                        typing.chose("service", String(index))
                    }
                    .accessibilityAddTraits(Int(shown.service) == index ? .isSelected : [])
                }
            }
        }

        ForEach(shown.fields, id: \.slot) { field(form, $0, typing) }

        Text(shown.eventsLabel).font(.heading).accessibilityAddTraits(.isHeader)

        ForEach(shown.events.indices, id: \.self) { index in
            Toggle(
                shown.events[index].label,
                isOn: Binding(
                    get: { shown.events[index].isOn },
                    set: {
                        form.tickEvent(event: UInt32(index), isOn: $0)
                        typing.chose("event.\(index)", String($0))
                    }
                )
            )
            .frame(minHeight: 44)
        }

        if let shares = shown.shares {
            field(form, shares, typing)
        }

        Toggle(
            shown.quietLabel,
            isOn: Binding(
                get: { shown.isQuiet },
                set: {
                    form.setQuiet(isQuiet: $0)
                    typing.chose("quiet", String($0))
                }
            )
        )
        .frame(minHeight: 44)

        ForEach(shown.quietFields, id: \.slot) { field(form, $0, typing) }

        if let help = shown.quietHelp {
            Quiet(help)
        }

        Choice(label: shown.pictureLabel, names: shown.pictures, chosen: Int(shown.picture)) {
            form.choosePicture(picture: UInt32($0))
            typing.chose("picture", String($0))
        }
        Quiet(shown.pictureHelp)

        field(form, shown.opens, typing)

        FormButtons(
            back: shown.backLabel,
            save: shown.saveLabel,
            refused: shown.refused,
            isWaiting: shown.isWaiting,
            onBack: finish
        ) {
            line.save({ form.save() }, answered: typing.redraw)
        }
    }

    @ViewBuilder
    private func field(_ form: PrinterReceiverForm, _ shown: ShownReceiverField, _ typing: Typing) -> some View {
        Field(
            label: shown.label,
            text: typing.text(
                "\(shown.slot)",
                isSecret: shown.isSecret,
                get: { form.text(slot: shown.slot) },
                set: { form.typeText(slot: shown.slot, text: $0) }
            ),
            example: shown.example,
            problem: shown.problem,
            isSecret: shown.isSecret
        )

        if let help = shown.help {
            Quiet(help)
        }
    }

    private func replay(_ form: PrinterReceiverForm, _ typed: [String: String]) {
        if let service = typed["service"].flatMap(UInt32.init) {
            form.chooseService(service: service)
        }

        for (key, text) in typed {
            if let slot = Self.slots.first(where: { "\($0)" == key }) {
                form.typeText(slot: slot, text: text)
            } else if let event = UInt32(key.dropFirst("event.".count)) {
                form.tickEvent(event: event, isOn: text == "true")
            } else if key == "quiet" {
                form.setQuiet(isQuiet: text == "true")
            } else if key == "picture", let picture = UInt32(text) {
                form.choosePicture(picture: picture)
            }
        }
    }
}
