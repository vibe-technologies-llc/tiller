import SwiftUI
import TillerMobile
import TillerPhone

struct PricesSection: View {
    let line: Line

    @SceneStorage private var isChanging: Bool

    init(line: Line) {
        self.line = line
        _isChanging = SceneStorage(wrappedValue: false, "settings.prices.\(line.saved.id)")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if isChanging {
                PriceScreen(line: line) { isChanging = false }
            } else if let entry = line.showing.prices {
                PressButton(label: entry.label, look: .primary, refused: entry.refused) {
                    if entry.refused == nil {
                        isChanging = true
                    }
                }

                if let refused = entry.refused {
                    Quiet(refused)
                }
            } else {
                Quiet("The prices are asked of the printer.")
            }
        }
        .onAppear {
            line.ask { $0.readStatistics(span: .all) }
            line.showing.wantPrices()
        }
    }
}

private struct PriceScreen: View {
    let line: Line
    let onDone: () -> Void

    var body: some View {
        FormScreen(
            line: line,
            name: "prices",
            make: { line.printer.changePrices() },
            replay: replay,
            isKept: { $0.shown().isKept },
            onDone: onDone
        ) { form, typing, finish in
            fields(of: form, shown: form.shown(), typing: typing, finish: finish)
        }
    }

    @ViewBuilder
    private func fields(
        of form: PrinterPriceForm,
        shown: ShownPriceForm,
        typing: Typing,
        finish: @escaping () -> Void
    ) -> some View {
        Text(shown.title).font(.heading).accessibilityAddTraits(.isHeader)
        Quiet(shown.about)

        Field(
            label: shown.signLabel,
            text: typing.text("sign", get: { form.sign() }, set: { form.typeSign(text: $0) }),
            example: shown.signExample,
            problem: shown.signProblem,
            keyboard: .default
        )

        Choice(label: shown.writtenLabel, names: shown.styles, chosen: Int(shown.style)) {
            form.chooseStyle(style: UInt32($0))
            typing.chose("style", String($0))
        }

        Quiet(shown.perKilogramLabel)

        ForEach(shown.materials.indices, id: \.self) { index in
            Field(
                label: shown.materials[index].material,
                text: typing.text(
                    "price.\(index)",
                    get: { form.price(material: UInt32(index)) },
                    set: { form.typePrice(material: UInt32(index), text: $0) }
                ),
                example: shown.noPriceExample,
                problem: shown.materials[index].problem,
                font: .figures,
                keyboard: .numbersAndPunctuation
            )
        }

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

    private func replay(_ form: PrinterPriceForm, _ typed: [String: String]) {
        for (key, text) in typed {
            if key == "sign" {
                form.typeSign(text: text)
            } else if key == "style", let style = UInt32(text) {
                form.chooseStyle(style: style)
            } else if let material = UInt32(key.dropFirst("price.".count)) {
                form.typePrice(material: material, text: text)
            }
        }
    }
}
