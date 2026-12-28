import Testing
import TillerMobile

@testable import TillerPhone

private let first = "bracket.gcode"
private let second = "clip.gcode"

private let aShortPrint = "G28\nM109 S200\nM83\nG1 X100 E1 F6000\nG1 X0 E1\n"

@MainActor
struct QueueAndHistoryTests {
    @Test func `the pages beyond the four of the bar are in the order of every app`() {
        #expect(PageHere.inTheBar.map(\.page) == [.dashboard, .files, .console, .cameras])
        #expect(PageHere.beyondTheBar.map(\.page) == [.queue, .history, .bedMesh, .viewer, .timelapse, .lights, .machine, .settings])
        #expect(PageHere.beyondTheBar(offered: [], open: .lights).map(\.page) == [.lights])
        #expect(PageHere.queue.title == "Queue")
    }

    @Test func `files are queued, moved and started, and a past print is printed again`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write(first, aShortPrint)
        try bench.write(second, aShortPrint)

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.ask { try? $0.openFolder(folder: "gcodes") }
        line.ask { $0.readQueue() }
        line.readTheHistory()

        try await until("the files") { line.showing.files?.total == 2 }

        for (count, name) in [first, second].enumerated() {
            let file = try #require(line.showing.files?.rows.first { $0.name == name })
            let enqueue = try #require(file.deeds.first { $0.deed == .enqueue }?.action)

            line.presses.press(enqueue)

            try await until("\(name) in the queue") { line.showing.queue.total == UInt32(count + 1) }
        }

        let last = try #require(line.showing.queue.rows.last)
        let up = try #require(last.deeds.first { $0.label == "Move up" }?.button)

        line.presses.press(up.action)

        try await until("the second in front") { line.showing.queue.rows.first?.name == second }

        line.presses.press(try #require(line.showing.queue.head).button.action)

        try await yes(to: line, until: "the first of the queue is over") {
            line.showing.history.rows.contains { $0.name == second && !$0.isUnderWay }
        }

        let past = try #require(line.showing.history.rows.first { $0.name == second })

        line.ask { $0.openPrint(id: past.id) }

        try await until("the print that was opened") {
            line.showing.printDetails?.print?.id == past.id && line.showing.printDetails?.print?.again?.refused == nil
        }

        let again = try #require(line.showing.printDetails?.print?.again)

        line.presses.press(again.action)

        try await until("the question") { line.presses.asked?.question.title == "Print \(second)?" }
        try await yes(to: line, until: "the print again") {
            line.showing.history.rows.filter { $0.name == second }.count == 2
        }

        line.ask { $0.closePrint() }

        try await until("no print open") { line.showing.printDetails?.print == nil }
    }

    private func yes(to line: Line, until what: String, _ holds: @MainActor () -> Bool) async throws {
        try await TillerPhoneTests.until(what) {
            if line.presses.asked?.question.isProvisional == false {
                line.presses.agree()
            }

            return holds()
        }
    }
}
