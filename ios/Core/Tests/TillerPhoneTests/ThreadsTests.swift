import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private final class Probe: Sendable {
    let letGo: @Sendable () -> Void

    init(letGo: @escaping @Sendable () -> Void) {
        self.letGo = letGo
    }

    deinit {
        letGo()
    }
}

@MainActor
struct ThreadsTests {
    @Test func `what changes before the main thread looks is read once and whole`() async throws {
        let handOver = HandOver()
        var read: [Set<PrinterArea>] = []

        handOver.read = { read.append($0) }
        handOver.changed(areas: [])
        handOver.changed(areas: [.print, .console])
        handOver.changed(areas: [.print, .files])

        #expect(read.isEmpty)

        try await until("the first reading") { !read.isEmpty }

        #expect(read == [[.print, .console, .files]])

        handOver.changed(areas: [.print])

        try await until("the second reading") { read.count == 2 }

        #expect(read.last == [.print])
    }

    @Test func `nothing told by several threads at once is lost`() async throws {
        let handOver = HandOver()
        let telling = PrinterArea.allOfThePages.map { area in (area, Hand("telling")) }
        var read: Set<PrinterArea> = []

        handOver.read = { areas in
            MainActor.assertIsolated()
            read.formUnion(areas)
        }

        for (area, hand) in telling {
            hand.run { handOver.changed(areas: [area]) }
            hand.finish()
        }

        try await until("every area") { read == Set(PrinterArea.allOfThePages) }
    }

    @Test func `a hand works in order and ends with what it was given`() {
        let hand = Hand("working")
        let done = Guarded<[Int]>([])

        for number in 0..<100 {
            hand.run { done.with { $0.append(number) } }
        }

        hand.waitForWhatWasAsked()
        hand.finish()

        #expect(done.with { $0 } == Array(0..<100))
        #expect(!hand.run {})
    }

    @Test func `the last reference is let go of by the hand and not by the main thread`() async throws {
        let hand = Hand("keeping")
        let keeping = Guarded<ObjectIdentifier?>(nil)
        let letGoBy = Guarded<ObjectIdentifier?>(nil)
        var wire: LetGoOn<Probe>? = LetGoOn(hand, Probe { letGoBy.with { $0 = ObjectIdentifier(Thread.current) } })

        hand.run { keeping.with { $0 = ObjectIdentifier(Thread.current) } }

        #expect(wire != nil)

        wire = nil

        try await until("the end of it") { letGoBy.with { $0 != nil } }

        #expect(letGoBy.with { $0 } == keeping.with { $0 })

        hand.finish()
    }
}

extension PrinterArea {
    fileprivate static let allOfThePages: [PrinterArea] = [
        .standing, .dashboard, .print, .temperatures, .movement, .outputs, .macros, .console, .notices, .files, .cameras,
    ]
}
