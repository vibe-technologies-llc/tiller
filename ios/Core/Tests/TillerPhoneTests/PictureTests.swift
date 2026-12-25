import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private typealias Point = SIMD2<Int>

private func quarterClockwise(_ point: Point) -> Point {
    Point(-point.y, point.x)
}

private func shown(_ point: Point, _ turn: PictureTurn) -> Point {
    switch turn {
    case .upright: point
    case .mirrored: Point(-point.x, point.y)
    case .upsideDown: Point(-point.x, -point.y)
    case .upsideDownMirrored: Point(point.x, -point.y)
    case .leftMirrored: Point(point.y, point.x)
    case .right: Point(-point.y, point.x)
    case .rightMirrored: Point(-point.y, -point.x)
    case .left: Point(point.y, -point.x)
    }
}

struct PictureTests {
    @Test(arguments: [0, 90, 180, 270] as [UInt16], [(false, false), (true, false), (false, true), (true, true)])
    func `a camera is turned first and mirrored after`(degrees: UInt16, mirrored: (across: Bool, down: Bool)) {
        let turn = PictureTurn(
            clockwiseDegrees: degrees, isMirroredAcross: mirrored.across, isMirroredDown: mirrored.down)

        for corner in [Point(1, 2), Point(-1, 2), Point(1, -2)] {
            let turned = (0..<degrees / 90).reduce(corner) { point, _ in quarterClockwise(point) }
            let wanted = Point(mirrored.across ? -turned.x : turned.x, mirrored.down ? -turned.y : turned.y)

            #expect(shown(corner, turn) == wanted)
        }

        #expect(turn.liesOnItsSide == (degrees % 180 != 0))
    }

    @Test func `a picture fits while neither side is empty or too long`() {
        let limits = PictureLimits(bytes: 1000, longestSide: 100)

        #expect(limits.fits(width: 100, height: 1))
        #expect(!limits.fits(width: 101, height: 1))
        #expect(!limits.fits(width: 1, height: 101))
        #expect(!limits.fits(width: 0, height: 1))
    }

    @Test func `every certificate of an authority is found and nothing around it`() {
        let pem = """
            Bag Attributes
            -----BEGIN CERTIFICATE-----
            b25l
            -----END CERTIFICATE-----
            between
            -----BEGIN CERTIFICATE-----\r
            dHdv\r
            -----END CERTIFICATE-----\r
            """

        #expect(certificatesIn(pem) == [Data("one".utf8), Data("two".utf8)])
        #expect(certificatesIn("nothing").isEmpty)
    }

    @Test @MainActor func `a picture is read up to the limit and no further`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("small.gcode", String(repeating: "a", count: 1000))
        try bench.write("large.gcode", String(repeating: "a", count: 100_001))

        let address = bench.address
        let source = PictureSource(authority: nil, limits: PictureLimits(bytes: 100_000, longestSide: 10)) {
            "http://\(address)\($0.address)"
        }

        #expect(await source.bytes(of: file("small.gcode"))?.count == 1000)
        #expect(await source.bytes(of: file("large.gcode")) == nil)
        #expect(await source.bytes(of: file("missing.gcode")) == nil)

        source.close()

        #expect(await source.bytes(of: file("small.gcode")) == nil)
    }

    private func file(_ name: String) -> ShownAddress {
        ShownAddress(address: "/server/files/gcodes/\(name)", isAtThePrinter: true)
    }
}
