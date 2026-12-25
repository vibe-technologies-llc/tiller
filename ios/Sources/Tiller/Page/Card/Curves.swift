import SwiftUI
import TillerMobile
import TillerPhone

struct Curves: View {
    private static let height: CGFloat = 160
    private static let secondsShown: UInt32 = 600

    let line: Line

    @State private var width: CGFloat = 0

    var body: some View {
        let curves = curvesNow

        VStack(alignment: .leading, spacing: 8) {
            Color.clear
                .frame(height: Self.height)
                .onGeometryChange(for: CGFloat.self, of: \.size.width) { width = $0 }
                .overlay {
                    if let curves {
                        Drawing(curves: curves)
                    }
                }
                .accessibilityElement()
                .accessibilityLabel(curves?.spoken ?? "")

            if let curves {
                Names(curves: curves.lines)
            }
        }
        .onAppear { line.ask { $0.readTemperatureCurves() } }
    }

    private var curvesNow: ShownCurves? {
        _ = line.showing.curvesDrawnAnew

        let area = Drawing.area(in: CGSize(width: width, height: Self.height))

        guard area.width > 0 else { return nil }

        return try? line.printer.temperatureCurves(width: area.width, height: area.height, seconds: Self.secondsShown)
    }
}

private struct Names: View {
    let curves: [ShownCurve]

    @Environment(\.paint) private var paint

    var body: some View {
        Flow(gap: 12) {
            ForEach(curves, id: \.name) { curve in
                HStack(spacing: 6) {
                    paint.of(curve).frame(width: 12, height: 3)
                    Text(curve.name).font(.label).foregroundStyle(paint.muted)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

private struct Drawing: View {
    private static let roomForLevels: CGFloat = 36
    private static let roomForMoments: CGFloat = 18
    private static let betweenMoments: CGFloat = 12

    let curves: ShownCurves

    @Environment(\.paint) private var paint

    static func area(in size: CGSize) -> CGRect {
        CGRect(
            x: roomForLevels,
            y: 0,
            width: max(size.width - roomForLevels, 0),
            height: max(size.height - roomForMoments, 0)
        )
    }

    var body: some View {
        Canvas { canvas, size in
            let area = Self.area(in: size)

            drawLevels(on: canvas, area)
            drawMoments(on: canvas, area)

            var inside = canvas

            inside.translateBy(x: area.minX, y: area.minY)
            drawLines(on: inside)
        }
    }

    private func drawLevels(on canvas: GraphicsContext, _ area: CGRect) {
        var above: CGFloat = 0

        for level in curves.levels.sorted(by: { $0.at < $1.at }) {
            let words = mark(level, on: canvas)
            let height = words.measure(in: area.size).height
            let top = min(max(level.at - height / 2, 0), area.maxY)

            canvas.stroke(
                Path { path in
                    path.move(to: CGPoint(x: area.minX, y: level.at))
                    path.addLine(to: CGPoint(x: area.maxX, y: level.at))
                },
                with: .color(paint.border)
            )

            if top >= above {
                canvas.draw(words, at: CGPoint(x: 0, y: top), anchor: .topLeading)
                above = top + height
            }
        }
    }

    private func drawMoments(on canvas: GraphicsContext, _ area: CGRect) {
        var free = area.maxX

        for moment in curves.moments.sorted(by: { $0.at > $1.at }) {
            let words = mark(moment, on: canvas)
            let width = words.measure(in: area.size).width
            let across = min(area.minX + moment.at - width / 2, area.maxX - width)

            if across >= area.minX && across + width <= free {
                canvas.draw(words, at: CGPoint(x: across, y: area.maxY), anchor: .topLeading)
                free = across - Self.betweenMoments
            }
        }
    }

    private func drawLines(on canvas: GraphicsContext) {
        for curve in curves.lines {
            let ink = GraphicsContext.Shading.color(paint.of(curve))

            for target in curve.targets {
                canvas.stroke(path(target), with: ink, style: StrokeStyle(lineWidth: 1, dash: [4, 4]))
            }

            for reading in curve.readings {
                canvas.stroke(path(reading), with: ink, style: StrokeStyle(lineWidth: 2, lineCap: .round))
            }
        }
    }

    private func mark(_ mark: ShownMark, on canvas: GraphicsContext) -> GraphicsContext.ResolvedText {
        canvas.resolve(Text(mark.label).font(.marks).foregroundStyle(paint.muted))
    }

    private func path(_ points: [CurvePoint]) -> Path {
        Path { $0.addLines(points.map { CGPoint(x: $0.across, y: $0.down) }) }
    }
}
