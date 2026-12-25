import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private let file = "bracket.gcode"

private func aLongPrint() -> String {
    "G28\nM109 S200\nM83\n" + String(repeating: "G1 X200 E1 F300\nG1 X0 E1\n", count: 400)
}

@MainActor
struct PrinterTests {
    @Test func `a print is started, paused, resumed and stopped from the phone alone`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write(file, aLongPrint())

        let line = try await printing(at: bench)
        let first = try #require(line.showing.job.job)

        #expect(first.name == file)
        #expect(first.next.label == "Pause")

        line.presses.press(first.next.action)

        try await until("the pause") { line.showing.job.job?.next.label == "Resume" }

        line.presses.press(try #require(line.showing.job.job).next.action)

        try await until("the print going on") { line.showing.job.job?.next.label == "Pause" }

        let cancel = try #require(line.showing.job.job?.cancel)

        line.presses.press(cancel.action)

        try await until("the question") { line.presses.asked?.question.title == "Cancel bracket.gcode?" }

        line.stop()

        #expect(line.presses.asked == nil)

        try await untilStopped(line)
    }

    @Test func `the stop goes ahead of presses that wait`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)
        let isHeldUp = DispatchSemaphore(value: 0)
        let wasSent = Guarded(false)

        line.ask { _ in isHeldUp.wait() }
        line.presses.press(.homeAll) { wasSent.with { $0 = true } }
        line.stop()

        try await untilStopped(line)

        #expect(!wasSent.with { $0 })

        isHeldUp.signal()

        try await until("the answer to what waited") { wasSent.with { $0 } }

        #expect(line.showing.movement.axes.allSatisfy { !$0.isHomed })
    }

    @Test func `a stop that was pressed is handed over before the app goes to the back`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)
        var isAway = false

        line.stop()
        desk.goesToTheBack { isAway = true }

        try await until("the app in the back") { isAway }

        #expect(line.showing.standing.emergencyStop.refused == nil || line.showing.standing.isOld)

        desk.comesToTheFront()

        try await untilStopped(line)
    }

    @Test func `a line of the console goes out as typed and what Klipper says to it comes back`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)
        var answer: Pressed?

        line.send("G1 X10") { answer = $0 }

        try await until("the line") { line.showing.console.lines.contains { $0.text == "G1 X10" } }
        try await until("the refusal") {
            line.showing.notices.contains { $0.words.contains("Must home axis first") }
        }
        try await until("the answer") { answer == .sent }

        let notice = try #require(line.showing.notices.first)

        line.ask { $0.dismiss(notice: notice.id) }

        try await until("no notice") { line.showing.notices.isEmpty }
    }

    @Test func `what the phone was told of a printer is there when the app starts again`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()

        try await until("its likeness") { desk.kept.printers.first?.likeness != nil }

        let kept = desk.kept
        var isAway = false

        desk.goesToTheBack { isAway = true }

        try await until("the app in the back") { isAway }

        let again = Desk(folder: bench.folder.appendingPathComponent("phone"))

        #expect(again.kept == kept)

        try await until("the line") { again.line != nil }

        #expect(again.line?.saved == kept.printers.first)

        again.remove(try #require(kept.printers.first))

        #expect(again.line == nil)
        #expect(again.kept.open == nil)
    }

    @Test func `a target typed in fahrenheit heats in celsius and a light keeps each channel asked`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)
        let bed = { line.showing.temperatures.heaters.first { $0.id == "heater_bed" } }

        try await until("the units") { !line.showing.settings.units.isEmpty && line.showing.settings.refused == nil }

        line.presses.press(line.showing.settings.units[0].choices[1].choose.action)

        try await until("fahrenheit") { bed()?.dial?.scale.unit == "°F" }

        let dial = try #require(bed()?.dial)

        #expect(try readSetting(dial: dial, text: "0") == .fits(value: 0))
        #expect(try readSetting(dial: dial, text: "140") == .fits(value: 140))

        line.presses.press(.tune(control: dial.control, value: 140))

        try await until("the target") { bed()?.target == "140 °F" }

        try await until("the light") { !line.showing.outputs.lights.isEmpty }

        let light = line.showing.outputs.lights[0]

        for (channel, percent) in [(light.channels[0].channel, 100.0), (light.channels[1].channel, 50.0)] {
            let action = try #require(try line.printer.lightWith(id: light.id, channel: channel, percent: percent))
            var isAnswered = false

            line.presses.press(action) { isAnswered = true }

            try await until("the answer") { isAnswered }
        }

        try await until("both channels") {
            line.showing.outputs.lights[0].channels.prefix(2).map(\.value) == [100, 50]
        }

        #expect(line.showing.spool == nil)
    }

    private func printing(at bench: Bench) async throws -> Line {
        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.presses.press(.start(file: file))

        try await until("the question") { line.presses.asked != nil }

        #expect(line.presses.asked?.question.title == "Print bracket.gcode?")

        try await until("the print after a yes to what is asked by then") {
            if line.presses.asked?.question.isProvisional == false {
                line.presses.agree()
            }

            return line.showing.job.job?.isUnderWay == true
        }

        return line
    }

    private func untilStopped(_ line: Line) async throws {
        try await until("the stop") { line.showing.standing.headline == "Klipper has shut down" }
    }
}
