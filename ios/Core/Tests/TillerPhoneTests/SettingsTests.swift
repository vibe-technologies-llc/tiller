import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

@MainActor
struct SettingsTests {
    @Test func `a theme is copied under a new name, read back and picked for this device`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        try await until("the themes") { line.showing.settings.refused == nil && !line.showing.settings.themes.isEmpty }

        let builtIn = try #require(line.showing.settings.themes.first)
        let form = try #require(line.printer.copyTheme(id: builtIn.id))

        form.typeText(slot: .name, text: "Workshop")

        #expect(form.save() == .sent)

        try await until("the theme") { line.showing.settings.themes.contains { $0.name == "Workshop" } }

        let made = try #require(line.showing.settings.themes.first { $0.name == "Workshop" })

        desk.choose(look: 2, isDarkAround: true)
        desk.pick(theme: made.id)

        try await until("the theme picked here") { desk.look.palette(isDarkAround: true).name == "Workshop" }
        try await until("the choice kept") {
            (try? Data(contentsOf: bench.folder.appendingPathComponent("phone/printers.json")))
                .map { String(decoding: $0, as: UTF8.self).contains("Workshop") } == true
        }
    }
}
