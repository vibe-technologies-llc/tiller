import SwiftUI
import TillerMobile
import TillerPhone

struct MacroSheet: View {
    let known: ShownMacro
    let line: Line
    let onDone: () -> Void

    @SceneStorage private var typed: TypedFields

    init(known: ShownMacro, line: Line, onDone: @escaping () -> Void) {
        self.known = known
        self.line = line
        self.onDone = onDone
        _typed = SceneStorage(wrappedValue: TypedFields(), "macros.typed.\(known.name)")
    }

    var body: some View {
        let run = line.printer.runOfMacro(
            name: known.name,
            fields: typed.fields.map { PrinterMacroField(parameter: $0.key, typed: $0.value) }
        )

        ForEach(known.parameters.indices, id: \.self) { index in
            let parameter = known.parameters[index]

            Field(
                label: parameter.name,
                text: Binding(
                    get: { typed.fields[parameter.name] ?? "" },
                    set: { typed.fields[parameter.name] = $0 }
                ),
                example: parameter.usual ?? "",
                problem: run.flatMap { $0.problems.indices.contains(index) ? $0.problems[index] : nil },
                font: .figures
            )
        }

        PressButton(
            label: "Run",
            look: .primary,
            refused: known.run.refused ?? run?.problems.compactMap(\.self).first,
            fillsItsRoom: true
        ) {
            if let action = run?.action {
                line.presses.press(action)
                onDone()
            }
        }
    }
}
