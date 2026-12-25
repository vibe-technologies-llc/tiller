import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private let file = "bracket.gcode"

private let aLongPrint = "G28\nM83\n" + String(repeating: "G1 X200 E1 F300\nG1 X0 E1\n", count: 400)

@MainActor
struct OtherPagesTests {
    @Test func `the machine is read, and during a print it says why nothing may reboot it`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write(file, aLongPrint)

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.ask { $0.readMachine() }

        try await until("the machine") { line.showing.machine.about != nil }

        try await print(file, on: line)
        try await until("the refusal of a reboot") { refusal(of: .reboot, on: line) != nil }

        #expect(refusal(of: .reboot, on: line)?.contains("print") == true)
        #expect(refusal(of: .shutDown, on: line) != nil)
    }

    @Test func `the bed is measured, and during a print measuring says why not`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write(file, aLongPrint)

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.ask { $0.readBedMesh() }

        try await until("a way to measure") { !line.showing.mesh.measure.isEmpty }

        let measure = try #require(line.showing.mesh.measure.first).button.action

        line.presses.press(measure)

        try await until("a mesh") {
            if line.presses.asked?.question.isProvisional == false {
                line.presses.agree()
            }

            return !line.showing.mesh.rows.isEmpty
        }

        #expect(line.showing.mesh.rows.allSatisfy { $0.shades.count == line.showing.mesh.columns.count })
        #expect(line.showing.mesh.scale.count == 3)
        #expect(line.showing.mesh.flatness != nil)

        try await print(file, on: line)
        try await until("the refusal") { line.showing.mesh.measure.first?.button.refused != nil }

        let refused = try #require(line.showing.mesh.measure.first?.button.refused)

        line.presses.press(measure)

        try await until("why it was not") { line.showing.notices.contains { $0.words.contains(refused) } }
    }

    @Test func `a film is listed, fetched from where it says, and deleted after a yes`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        try bench.keepAFilm("timelapse_cube 1.mp4", "a film")

        line.readTheTimelapse()

        try await until("the film") { line.showing.timelapse.films.map(\.name).count == 1 }

        let film = try #require(line.showing.timelapse.films.first)
        let fetched = await line.pictures.bytes(of: ShownAddress(address: film.fetch, isAtThePrinter: true))

        #expect(film.isAVideo)
        #expect(fetched == Data("a film".utf8))

        line.presses.press(film.delete.action)

        try await until("the question") { line.presses.asked != nil }

        line.presses.agree()

        try await until("no film") { line.showing.timelapse.films.isEmpty }
    }

    private func refusal(of deed: PrinterMachineDeed, on line: Line) -> String? {
        line.showing.machine.computerButtons.first { button in
            if case .machine(let found) = button.action { found == deed } else { false }
        }?.refused
    }

    private func print(_ file: String, on line: Line) async throws {
        line.presses.press(.start(file: file))

        try await until("the print") {
            if line.presses.asked?.question.isProvisional == false {
                line.presses.agree()
            }

            return line.showing.job.job?.isUnderWay == true
        }
    }
}
