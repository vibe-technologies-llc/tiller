import Testing
import TillerMobile

@testable import TillerPhone

@MainActor
struct CommandPromptTests {
    @Test func `a suggestion is taken, sent and then found among the earlier commands`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)
        let prompt = CommandPrompt(line.printer.commandLine(), restored: "")
        var answer: Pressed?

        try await until("the suggestions") {
            prompt.type("")
            prompt.type("BED_MESH_CLE")
            return prompt.shown.completions.first?.found == "BED_MESH_CLE"
        }

        let taken = prompt.take(0)

        #expect(taken.hasPrefix("BED_MESH_CLEAR"))

        let script = try #require(prompt.send(taken))

        line.send(script) { answer = $0 }

        try await until("the answer") { answer == .sent }

        prompt.sent()

        #expect(prompt.shown.text == "")

        try await until("the earlier command") { prompt.older() == script }

        #expect(prompt.newer() == "")
    }

    @Test func `what was typed before is handed back`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        let prompt = CommandPrompt(line.printer.commandLine(), restored: "M117 hi 😀")

        #expect(prompt.shown.text == "M117 hi 😀")
        #expect(prompt.shown.cursor == UInt32("M117 hi 😀".utf16.count))
    }
}
