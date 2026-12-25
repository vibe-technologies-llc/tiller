import SwiftUI
import TillerMobile

struct HeatMap: View {
    private static let tallest: CGFloat = 420

    let mesh: ShownMesh

    @State private var width: CGFloat = 0
    @Environment(\.paint) private var paint

    var body: some View {
        let cells = MeshRoom(width: width, mesh: mesh, tallest: Self.tallest)

        Color.clear
            .frame(height: cells.height)
            .onGeometryChange(for: CGFloat.self, of: \.size.width) { width = $0 }
            .overlay {
                Canvas { canvas, _ in
                    draw(on: canvas, cells)
                }
                .accessibilityChildren {
                    ForEach(mesh.rows.indices, id: \.self) { index in
                        let row = mesh.rows[index]

                        Text("y \(row.name): \(row.heights.joined(separator: ", "))")
                    }
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(mesh.flatness?.headline ?? "Heights of the bed")
    }

    private func draw(on canvas: GraphicsContext, _ cells: MeshRoom) {
        for (down, row) in mesh.rows.enumerated() {
            canvas.draw(mark(row.name), at: cells.besideRow(down), anchor: .trailing)

            for (across, shade) in row.shades.enumerated() {
                guard let shade, paint.heights.indices.contains(Int(shade)) else { continue }

                let cell = cells.cell(across: across, down: down)
                let number = canvas.resolve(
                    Text(row.heights[across]).font(.marks).foregroundStyle(paint.heightInk))
                let size = number.measure(in: cell.size)

                canvas.fill(Path(roundedRect: cell, cornerRadius: 3), with: .color(paint.heights[Int(shade)]))

                if size.width < cell.width - 2 && size.height < cell.height {
                    canvas.draw(number, at: CGPoint(x: cell.midX, y: cell.midY))
                }
            }
        }

        var free = -CGFloat.infinity

        for (across, name) in mesh.columns.enumerated() {
            let words = canvas.resolve(mark(name))
            let taken = words.measure(in: CGSize(width: cells.width, height: .infinity)).width
            let left = cells.underColumn(across).x - taken / 2

            if left >= free {
                canvas.draw(words, at: cells.underColumn(across), anchor: .top)
                free = left + taken + 4
            }
        }
    }

    private func mark(_ words: String) -> Text {
        Text(words).font(.marks).foregroundStyle(paint.muted)
    }
}

private struct MeshRoom {
    private static let beside: CGFloat = 40
    private static let under: CGFloat = 18
    private static let gap: CGFloat = 2

    let width: CGFloat
    let cellWidth: CGFloat
    let cellHeight: CGFloat
    let height: CGFloat

    init(width: CGFloat, mesh: ShownMesh, tallest: CGFloat) {
        let columns = CGFloat(max(mesh.columns.count, 1))
        let rows = CGFloat(max(mesh.rows.count, 1))

        self.width = width
        cellWidth = max((width - Self.beside) / columns, 0)
        cellHeight = min(cellWidth, tallest / rows)
        height = cellHeight * rows + Self.under
    }

    func cell(across: Int, down: Int) -> CGRect {
        CGRect(
            x: Self.beside + CGFloat(across) * cellWidth,
            y: CGFloat(down) * cellHeight,
            width: max(cellWidth - Self.gap, 0),
            height: max(cellHeight - Self.gap, 0)
        )
    }

    func besideRow(_ down: Int) -> CGPoint {
        CGPoint(x: Self.beside - 4, y: (CGFloat(down) + 0.5) * cellHeight)
    }

    func underColumn(_ across: Int) -> CGPoint {
        CGPoint(x: Self.beside + (CGFloat(across) + 0.5) * cellWidth, y: height - Self.under + 2)
    }
}
