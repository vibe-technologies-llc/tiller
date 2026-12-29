public struct MeshCell: Equatable, Hashable, Sendable {
    public let column: Int
    public let row: Int

    public init(column: Int, row: Int) {
        self.column = column
        self.row = row
    }
}

public struct MeshRoom: Equatable, Sendable {
    public static let beside: Double = 40
    public static let under: Double = 18
    public static let gap: Double = 2

    public let width: Double
    public let columns: Int
    public let rows: Int
    public let cellWidth: Double
    public let cellHeight: Double
    public let height: Double

    public init(width: Double, columns: Int, rows: Int, tallest: Double) {
        let across = Double(max(columns, 1))
        let down = Double(max(rows, 1))

        self.width = width
        self.columns = columns
        self.rows = rows
        cellWidth = max((width - Self.beside) / across, 0)
        cellHeight = min(cellWidth, max(tallest, 0) / down)
        height = cellHeight * down + Self.under
    }

    public func left(across: Int) -> Double {
        Self.beside + Double(across) * cellWidth
    }

    public func top(down: Int) -> Double {
        Double(down) * cellHeight
    }

    public func cellUnder(x: Double, y: Double) -> MeshCell? {
        guard columns > 0, rows > 0, cellWidth > 0, cellHeight > 0 else { return nil }
        guard x.isFinite, y.isFinite else { return nil }

        let across = x - Self.beside
        guard across >= 0, y >= 0 else { return nil }

        let column = Int(across / cellWidth)
        let row = Int(y / cellHeight)

        guard column >= 0, column < columns, row >= 0, row < rows else { return nil }

        return MeshCell(column: column, row: row)
    }
}
