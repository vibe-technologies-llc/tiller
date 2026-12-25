import SwiftUI

struct HeightsLegend: View {
    let scale: [String]

    @Environment(\.paint) private var paint

    var body: some View {
        VStack(spacing: 4) {
            HStack(spacing: 0) {
                ForEach(paint.heights.indices, id: \.self) { paint.heights[$0] }
            }
            .frame(height: 10)
            .accessibilityHidden(true)

            HStack {
                ForEach(scale.indices, id: \.self) { index in
                    if index > 0 {
                        Spacer(minLength: 8)
                    }

                    Text(scale[index]).font(.smallFigures).foregroundStyle(paint.muted)
                }
            }
        }
    }
}
