import SwiftUI
import TillerMobile
import TillerPhone

enum HeaderShape {
    case tall
    case low
    case onlyTheStop
}

struct Header: View {
    let line: Line
    let hasSeveralPrinters: Bool
    let shape: HeaderShape
    let onPrinters: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        let heaters = line.showing.temperatures.heaters

        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 12) {
                if shape != .onlyTheStop {
                    PrinterName(line: line, onPrinters: onPrinters)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }

                if shape == .low {
                    Heaters(heaters: heaters).frame(maxWidth: .infinity, alignment: .leading)
                }

                EmergencyStop(line: line, hasSeveralPrinters: hasSeveralPrinters)
            }

            if shape == .tall {
                Heaters(heaters: heaters)
            }
        }
        .padding(.leading, shape == .onlyTheStop ? 12 : 16)
        .padding(.trailing, 12)
        .padding(.vertical, shape == .tall ? 8 : 4)
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .background(paint.panel)
        .overlay(alignment: .bottom) {
            if shape != .onlyTheStop {
                Rule()
            }
        }
    }
}

private struct PrinterName: View {
    let line: Line
    let onPrinters: () -> Void

    var body: some View {
        let standing = line.showing.standing

        Button(action: onPrinters) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(line.printer.name()).font(.heading).lineLimit(1)
                    GlyphView(.down).font(.caption)
                }
                StateWords(words: standing.headline, tone: standing.tone).lineLimit(2)
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint("All printers")
    }
}

private struct EmergencyStop: View {
    let line: Line
    let hasSeveralPrinters: Bool

    @Environment(\.paint) private var paint

    var body: some View {
        let offer = line.showing.standing.emergencyStop
        let isOffered = offer.refused == nil
        let named = stopOf(printer: line.printer.name())
        let shape = RoundedRectangle(cornerRadius: 6)

        Button(action: line.stop) {
            HStack(spacing: 8) {
                GlyphView(.stop)
                Text(hasSeveralPrinters ? named : "Stop").lineLimit(2).minimumScaleFactor(0.7)
            }
            .font(.heading)
            .foregroundStyle(isOffered ? paint.ground : paint.danger)
            .padding(.horizontal, 14)
            .frame(minWidth: 104, maxWidth: 180, minHeight: 56)
            .fixedSize(horizontal: true, vertical: false)
            .background(isOffered ? paint.danger : .clear, in: shape)
            .overlay { shape.strokeBorder(isOffered ? paint.danger : paint.border) }
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .layoutPriority(1)
        .accessibilityLabel(hasSeveralPrinters ? named : offer.label)
        .accessibilityValue(offer.refused ?? "")
        .accessibilitySortPriority(1)
    }
}

private struct Heaters: View {
    let heaters: [ShownHeater]

    @Environment(\.paint) private var paint

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 24) {
                ForEach(heaters, id: \.id) { heater in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(heater.name).font(.label).foregroundStyle(paint.muted)
                        HStack(spacing: 8) {
                            Text(heater.temperature).foregroundStyle(heater.isOn ? paint.heat : paint.text)
                            Text("/ \(heater.target)").foregroundStyle(paint.muted)
                        }
                        .font(.figures)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }
}
