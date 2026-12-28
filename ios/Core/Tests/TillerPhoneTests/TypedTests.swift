import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

private struct Objects: Decodable {
    struct Result: Decodable {
        struct Status: Decodable {
            struct Toolhead: Decodable {
                let position: [Double]
            }

            struct GcodeMove: Decodable {
                let homing_origin: [Double]
                let speed_factor: Double
            }

            let toolhead: Toolhead
            let gcode_move: GcodeMove
        }

        let status: Status
    }

    let result: Result
}

struct TypedEntryTests {
    @Test func `what is shown follows the printer until something is typed`() {
        let untouched = TypedEntry()

        #expect(untouched.shown(reported: "100", held: nil) == "100")
        #expect(untouched.shown(reported: "87", held: nil) == "87")
        #expect(untouched.typing("87", shown: "87") == untouched)
    }

    @Test func `what was typed stays until a drag replaces it`() {
        let typed = TypedEntry().typing("8x", shown: "100")

        #expect(typed.shown(reported: "120", held: nil) == "8x")
        #expect(typed.dragged(to: "42") == TypedEntry())
        #expect(typed.dragged(to: nil) == typed)
        #expect(TypedEntry().shown(reported: "100", held: "42") == "42")
    }

    @Test func `what was sent follows the printer again and what was refused stays to be corrected`() {
        #expect(TypedEntry(typed: "87").sent(refused: nil) == TypedEntry())
        #expect(TypedEntry(typed: "500").sent(refused: "At most 200") == TypedEntry(typed: "500"))
    }
}

@MainActor
struct TypedValuesTests {
    @Test func `typed steps, lengths and speeds reach the printer and what does not fit is told`() async throws {
        let bench = try await Bench(longestExtrusion: 200)

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.presses.press(.tune(control: .target(id: "extruder", degrees: .celsius), value: 210))
        line.presses.press(.homeAll)

        try await until("a homed printer with a hot nozzle") {
            line.showing.movement.axes.allSatisfy(\.isHomed)
                && line.showing.movement.filament.all.first?.forth.button.refused == nil
        }

        let offset = line.printer.chosenStride(kind: .zOffset, text: "0,02")
        let across = line.printer.chosenStride(kind: .x, text: "7,5")
        let filament = line.printer.chosenStride(kind: .filament, text: "120")
        let speed = try typedSetting(dial: line.showing.movement.speed, text: "87")

        line.presses.press(offset.stride.back.button.action)
        line.presses.press(across.stride.forth.button.action)
        line.presses.press(filament.stride.forth.button.action)
        line.presses.press(speed.button.action)

        try await arrive(at: bench)

        let beyond = line.printer.chosenStride(kind: .filament, text: "201")

        #expect(beyond.problem == "At most 200 mm")

        line.presses.press(beyond.stride.forth.button.action)

        try await until("the refusal in words") {
            line.showing.notices.contains { $0.words == "At most 200 mm" }
        }
    }

    private func arrive(at bench: Bench) async throws {
        let end = ContinuousClock.now + .seconds(20)

        while ContinuousClock.now < end {
            if let status = await status(of: bench), status.toolhead.position[0] == 7.5,
                status.toolhead.position[3] == 120, status.gcode_move.homing_origin[2] == -0.02,
                status.gcode_move.speed_factor == 0.87
            {
                return
            }

            try await Task.sleep(for: .milliseconds(20))
        }

        Issue.record("the typed values never reached the printer: \(String(describing: await status(of: bench)))")
    }

    private func status(of bench: Bench) async -> Objects.Result.Status? {
        let query = "http://\(bench.address)/printer/objects/query?toolhead&gcode_move"

        guard let url = URL(string: query), let (data, _) = try? await URLSession.shared.data(from: url) else {
            return nil
        }

        return try? JSONDecoder().decode(Objects.self, from: data).result.status
    }
}
