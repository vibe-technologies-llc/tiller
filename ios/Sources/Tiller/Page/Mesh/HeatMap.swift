import SwiftUI
import TillerMobile
import TillerPhone

struct HeatMap: View {
    private static let tallest: Double = 420
    private static let outline: CGFloat = 3
    private static let slideSlop: CGFloat = 6

    let mesh: ShownMesh
    let readingAt: (UInt32, UInt32) -> ShownMeshReading?

    @State private var width: CGFloat = 0
    @State private var pointed: MeshCell?
    @State private var isSliding: Bool?
    @Environment(\.paint) private var paint

    var body: some View {
        let cells = MeshRoom(
            width: Double(width),
            columns: mesh.columns.count,
            rows: mesh.rows.count,
            tallest: Self.tallest
        )
        let reading = pointed.flatMap { readingAt(mesh.firstRow + UInt32($0.row), UInt32($0.column)) }
        let identity = MeshIdentity(
            name: mesh.name,
            firstRow: mesh.firstRow,
            columns: mesh.columns,
            rows: mesh.rows
        )

        VStack(alignment: .leading, spacing: 6) {
            Color.clear
                .frame(height: cells.height)
                .onGeometryChange(for: CGFloat.self, of: \.size.width) { width = $0 }
                .overlay {
                    Canvas { canvas, _ in
                        draw(on: canvas, cells)
                    }
                    .onTapGesture { location in
                        let cell = probed(at: location, cells: cells)

                        pointed = cell == pointed ? nil : cell
                    }
                    .simultaneousGesture(
                        DragGesture(minimumDistance: 10)
                            .onChanged { value in
                                if isSliding == nil {
                                    let across = abs(value.translation.width)
                                    let down = abs(value.translation.height)

                                    if across >= Self.slideSlop || down >= Self.slideSlop {
                                        isSliding = across > down
                                    }
                                }

                                if isSliding == true {
                                    pointed = probed(at: value.location, cells: cells)
                                }
                            }
                            .onEnded { _ in
                                isSliding = nil
                            }
                    )
                    .accessibilityChildren {
                        ForEach(mesh.rows.indices, id: \.self) { index in
                            Text(mesh.rows[index].spoken)
                        }
                    }
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(mesh.flatness?.headline ?? "Heights of the bed")

            ZStack(alignment: .topLeading) {
                Text(" \n ").hidden()
                Text(reading?.spoken ?? "")
            }
            .font(.smallFigures)
            .foregroundStyle(paint.text)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityHidden(reading == nil)
        }
        .onChange(of: identity) {
            pointed = nil
        }
    }

    private func probed(at location: CGPoint, cells: MeshRoom) -> MeshCell? {
        guard let cell = cells.cellUnder(x: Double(location.x), y: Double(location.y)) else {
            return nil
        }

        let hasReading = readingAt(mesh.firstRow + UInt32(cell.row), UInt32(cell.column)) != nil

        return hasReading ? cell : nil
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

        if let pointed,
            mesh.rows.indices.contains(pointed.row),
            mesh.rows[pointed.row].shades.indices.contains(pointed.column),
            mesh.rows[pointed.row].shades[pointed.column] != nil
        {
            let inset = Self.outline / 2
            let cell = cells.cell(across: pointed.column, down: pointed.row).insetBy(dx: inset, dy: inset)

            canvas.stroke(
                Path(roundedRect: cell, cornerRadius: 3),
                with: .color(paint.accent),
                lineWidth: Self.outline
            )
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

private struct MeshIdentity: Equatable {
    let name: String?
    let firstRow: UInt32
    let columns: [String]
    let rows: [ShownMeshRow]
}

private extension MeshRoom {
    func cell(across: Int, down: Int) -> CGRect {
        CGRect(
            x: left(across: across),
            y: top(down: down),
            width: max(cellWidth - Self.gap, 0),
            height: max(cellHeight - Self.gap, 0)
        )
    }

    func besideRow(_ down: Int) -> CGPoint {
        CGPoint(x: Self.beside - 4, y: (Double(down) + 0.5) * cellHeight)
    }

    func underColumn(_ across: Int) -> CGPoint {
        CGPoint(x: Self.beside + (Double(across) + 0.5) * cellWidth, y: height - Self.under + 2)
    }
}
