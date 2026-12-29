import Testing

@testable import TillerPhone

struct MeshRoomTests {
    @Test func `cells are square while there is room below`() {
        let room = MeshRoom(width: 540, columns: 5, rows: 5, tallest: 800)

        #expect(room.cellWidth == 100)
        #expect(room.cellHeight == 100)
        #expect(room.height == 518)
        #expect(room.left(across: 2) == 240)
    }

    @Test func `cells are flattened where the map would be taller than allowed`() {
        let room = MeshRoom(width: 1040, columns: 5, rows: 5, tallest: 300)

        #expect(room.cellHeight == 60)
        #expect(room.height == 318)
    }

    @Test func `a point inside the map finds its cell and edges stay in bounds`() {
        let room = MeshRoom(width: 540, columns: 5, rows: 5, tallest: 800)

        #expect(room.cellUnder(x: 40, y: 0) == MeshCell(column: 0, row: 0))
        #expect(room.cellUnder(x: 139.9, y: 99.9) == MeshCell(column: 0, row: 0))
        #expect(room.cellUnder(x: 140, y: 0) == MeshCell(column: 1, row: 0))
        #expect(room.cellUnder(x: 290, y: 350) == MeshCell(column: 2, row: 3))
        #expect(room.cellUnder(x: 539.9, y: 499.9) == MeshCell(column: 4, row: 4))
    }

    @Test func `the room beside and under the map and anything outside gives no cell`() {
        let room = MeshRoom(width: 540, columns: 5, rows: 5, tallest: 800)

        #expect(room.cellUnder(x: 0, y: 10) == nil)
        #expect(room.cellUnder(x: 39.9, y: 10) == nil)
        #expect(room.cellUnder(x: -5, y: 10) == nil)
        #expect(room.cellUnder(x: 100, y: -1) == nil)
        #expect(room.cellUnder(x: 540, y: 10) == nil)
        #expect(room.cellUnder(x: 100, y: 500) == nil)
        #expect(room.cellUnder(x: 100, y: 515) == nil)
        #expect(room.cellUnder(x: .nan, y: 10) == nil)
        #expect(room.cellUnder(x: 100, y: .infinity) == nil)
    }

    @Test func `an empty or zero-width map gives no cell`() {
        let empty = MeshRoom(width: 540, columns: 0, rows: 5, tallest: 800)
        let narrow = MeshRoom(width: 40, columns: 5, rows: 5, tallest: 800)

        #expect(empty.cellUnder(x: 100, y: 100) == nil)
        #expect(narrow.cellUnder(x: 40, y: 10) == nil)
    }
}
