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

    @Test func `an import of a Moonraker's prints is offered on an empty history and every refusal is told`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.readTheHistory()

        try await until("the empty history that offers an import") {
            line.showing.history.blank != nil && line.showing.history.importLabel == "Import prints"
        }

        let form = line.printer.newPrintImport()

        form.send()

        #expect(form.shown().problem == "Enter the address of the Moonraker.")
        #expect(form.shown().title == "Import prints from Moonraker")

        form.typeAddress(text: "127.0.0.1:1")
        form.typeApiKey(text: "a-secret-key")

        #expect(form.shown().problem == nil)
        #expect(!String(describing: form.shown()).contains("a-secret-key"))

        let heard = line.showing.heard

        line.save(
            {
                form.send()
                return nil
            },
            answered: {}
        )

        try await until("the refusal, told to the views") {
            line.showing.heard > heard && form.shown().problem?.contains("did not answer") == true
        }

        #expect(form.shown().came == nil)
        #expect(form.apiKey() == "a-secret-key")

        line.disconnect()

        try await until("the line let go") {
            form.send()

            return form.shown().problem == "Nothing is sent while the printer is not connected."
        }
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
