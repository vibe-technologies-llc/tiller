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

    @Test func `a unit and a preset are changed and read back`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        try await until("the units") { !line.showing.settings.units.isEmpty }

        let fahrenheit = try #require(line.showing.settings.units.first?.choices.last)

        line.presses.press(fahrenheit.choose.action)

        try await until("fahrenheit") { line.showing.settings.units.first?.choices.last?.isOn == true }
        try await until("that a preset can be made") { line.showing.settings.newPreset.refused == nil }

        var typed = TypedFields()
        let form = line.printer.newPreset()

        typed.keep("Test PLA", as: "name", isSecret: false)
        form.typeText(slot: .name, text: "Test PLA")
        form.typeText(slot: .heater(heater: 0), text: "410")

        #expect(form.save() == .sent)

        try await until("the preset") { line.showing.settings.presets.contains { $0.name == "Test PLA" } }
        try await until("that it is kept") { form.shown().isKept }

        #expect(TypedFields(rawValue: typed.rawValue)?.fields == ["name": "Test PLA"])
    }
}
