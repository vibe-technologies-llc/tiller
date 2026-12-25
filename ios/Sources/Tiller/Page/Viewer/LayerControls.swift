import SwiftUI
import TillerMobile
import TillerPhone

struct LayerControls: View {
    let page: ShownViewerPage
    let open: ShownOpenFile
    let viewing: Viewing

    @State private var held: UInt32?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 4) {
                button(.layerDown, glyph: .down)

                if page.layers > 1 {
                    slider
                } else {
                    Spacer(minLength: 0)
                }

                button(.layerUp, glyph: .up)
            }

            Text(open.layer).font(.figures).accessibilityHidden(true)

            if let printed = open.printed {
                Quiet(printed)
            }

            if open.canFollow {
                Toggle(open.followLabel, isOn: Binding(get: { open.follows }, set: viewing.follow))
                    .frame(minHeight: 44)
            }
        }
    }

    private var slider: some View {
        Slider(value: Binding(get: { Double(held ?? page.layerNumber) }, set: hold), in: 0...Double(page.layers - 1)) {
            Text("Layer")
        } onEditingChanged: { isHeld in
            if !isHeld, let held {
                viewing.goToLayer(held) { self.held = nil }
            }
        }
        .frame(minHeight: 44)
        .accessibilityValue(open.layer)
        .accessibilityAdjustableAction { direction in
            viewing.step(direction == .increment ? .layerUp : .layerDown)
        }
    }

    private func hold(_ value: Double) {
        let layer = UInt32(max(value.rounded(), 0))

        if layer != held {
            held = layer
            viewing.goToLayer(layer)
        }
    }

    @ViewBuilder
    private func button(_ wanted: PrinterViewerStep, glyph: Glyph) -> some View {
        if let step = open.steps.first(where: { $0.step == wanted }) {
            GlyphButton(glyph: glyph, spoken: step.label) { viewing.step(step.step) }
                .opacity(step.refused == nil ? 1 : 0.45)
                .accessibilityValue(step.refused ?? "")
        }
    }
}
