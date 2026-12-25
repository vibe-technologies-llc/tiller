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
