import SwiftUI

struct Choice: View {
    let label: String
    let names: [String]
    let chosen: Int
    var isNamed = true
    let onChoose: (Int) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if isNamed {
                Quiet(label).accessibilityHidden(true)
            }

            Picker(label, selection: Binding(get: { chosen }, set: { onChoose($0) })) {
                ForEach(names.indices, id: \.self) { Text(names[$0]).tag($0) }
            }
            .pickerStyle(.segmented)
            .controlSize(.large)
        }
    }
}
