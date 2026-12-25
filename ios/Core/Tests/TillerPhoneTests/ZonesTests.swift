import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

struct ZonesTests {
    private let christmas = Date(timeIntervalSince1970: 1_798_156_800)

    @Test func `a zone with summer time names each change with what holds from then on`() throws {
        let berlin = try #require(TimeZone(identifier: "Europe/Berlin"))
        let changes = changesOf(berlin, around: christmas)

        #expect(changes.count == 9)
        #expect(changes.map(\.sinceEpochSeconds) == changes.map(\.sinceEpochSeconds).sorted())
        #expect(changes.prefix(4).map(\.offsetSeconds) == [3600, 7200, 3600, 7200])
        #expect(changes.contains(ZoneChange(sinceEpochSeconds: 1_806_195_600, offsetSeconds: 7200)))
    }

    @Test func `a zone without any has the one offset`() throws {
        let india = try #require(TimeZone(identifier: "Asia/Kolkata"))

        #expect(changesOf(india, around: christmas).map(\.offsetSeconds) == [19800])
    }
}
