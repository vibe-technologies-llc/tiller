import Testing
import TillerMobile

@testable import TillerPhone

private let file = "brackets.gcode"
private let left = "BRACKET_LEFT"
private let right = "BRACKET_RIGHT"

private func aLabelledPrint() -> String {
    let moves = String(repeating: "G1 X200 E1 F300\nG1 X0 E1\n", count: 25)

    return """
        EXCLUDE_OBJECT_DEFINE NAME=bracket_left CENTER=50,50 POLYGON=[[40,40],[60,40],[60,60],[40,60]]
        EXCLUDE_OBJECT_DEFINE NAME=bracket_right CENTER=150,50 POLYGON=[[140,40],[160,40],[160,60],[140,60]]
        G28
        M109 S200
        M83
        EXCLUDE_OBJECT_START NAME=bracket_left
        \(moves)EXCLUDE_OBJECT_END NAME=bracket_left
        EXCLUDE_OBJECT_START NAME=bracket_right
        \(moves)EXCLUDE_OBJECT_END NAME=bracket_right

        """
}

private func part(_ name: String, isLeftOut: Bool = false) -> ShownPart {
    ShownPart(
        name: name,
        isLeftOut: isLeftOut,
        isCurrent: false,
        state: isLeftOut ? "Left out" : nil,
        leaveOut: ShownButton(action: .leaveOut(part: name), label: "Leave out", refused: nil, isWaiting: false),
        spoken: "Leave out \(name)"
    )
}

private let before = [part(left), part(right)]
private let after = [part(left), part(right, isLeftOut: true)]

private func inUse(_ change: (inout PartsInUse) -> Void) -> Bool {
    var inUse = PartsInUse()

    _ = inUse.isSummaryDue(after: before)
    change(&inUse)

    return inUse.isSummaryDue(after: after)
}

struct PartsInUseTests {
    @Test func `the summary takes the focus after this phone's own press`() {
        #expect(inUse { $0.press(right) })
    }

    @Test func `the summary takes the focus when the button that had it goes`() {
        #expect(inUse { $0.focus(.part(right), among: before) })
        #expect(
            inUse {
                $0.focus(.part(right), among: before)
                $0.focus(nil, among: after)
            }
        )
    }

    @Test func `focus is left alone when somebody else leaves a part out`() {
        #expect(!inUse { _ in })
        #expect(!inUse { $0.focus(.part(left), among: before) })
        #expect(
            !inUse {
                $0.focus(.part(right), among: before)
                $0.focus(nil, among: before)
            }
        )
        #expect(
            !inUse {
                $0.focus(.part(right), among: before)
                $0.focus(.summary, among: before)
            }
        )
    }

    @Test func `a press answered with no moves nothing later`() {
        #expect(
            !inUse {
                $0.press(right)
                $0.decline()
            }
        )
    }
}

@MainActor
struct PartsTests {
    @Test func `a labelled print lists its parts and leaves one out after the yes`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write(file, aLabelledPrint())

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)
        let parts = { line.showing.job.job?.parts }

        line.presses.press(.start(file: file))

        try await until("the first part being printed") {
            if line.presses.asked?.question.isProvisional == false {
                line.presses.agree()
            }

            return parts()?.rows.first?.isCurrent == true
        }

        let shown = try #require(parts())
        let second = try #require(shown.rows.last)

        #expect(shown.heading == "Parts")
        #expect(shown.summary == "2 parts")
        #expect(shown.rows.map(\.name) == [left, right])
        #expect(shown.rows.first?.state == "Printing now")
        #expect(second.spoken == "Leave out BRACKET_RIGHT")

        line.presses.press(second.leaveOut.action)

        try await until("the question") { line.presses.asked?.question.title == "Leave out BRACKET_RIGHT?" }

        #expect(parts()?.rows.last?.isLeftOut == false)

        line.presses.agree()

        try await until("the row saying so") { parts()?.rows.last?.isLeftOut == true }

        #expect(parts()?.rows.last?.state == "Left out")
        #expect(parts()?.summary == "2 parts, 1 left out")
    }
}
