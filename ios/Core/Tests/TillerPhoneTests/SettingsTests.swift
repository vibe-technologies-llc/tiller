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

    @Test func `a receiver is made and renamed, its code let go, and its secrets saved in no text`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        line.ask { $0.readReceivers() }

        try await until("that nobody is told") { line.showing.receivers?.nothing != nil }

        let setUp = try #require(line.showing.receivers?.setUp)

        line.presses.press(setUp.action)

        try await until("the code") { line.printer.receiverCode() != nil }

        line.printer.forgetTheCode()

        #expect(line.printer.receiverCode() == nil)

        let token = "a-token-of-the-hook"
        let form = line.printer.newReceiver()
        let services = try #require(form.shown().services)
        let webhook = try #require(services.firstIndex(of: "Webhook"))

        form.chooseService(service: UInt32(webhook))

        var typed = TypedFields()

        for field in form.shown().fields {
            let text = field.slot == .name ? "Shed" : field.slot == .address ? "http://127.0.0.1:9/hook" : token

            typed.keep(text, as: "\(field.slot)", isSecret: field.isSecret)
            form.typeText(slot: field.slot, text: text)
        }

        #expect(form.shown().fields.contains { $0.slot == .token && $0.isSecret })
        #expect(form.save() == .sent)

        try await until("the receiver") { line.showing.receivers?.rows.contains { $0.name == "Shed" } == true }

        let made = try #require(line.showing.receivers?.rows.first { $0.name == "Shed" })
        let change = try #require(line.printer.changeReceiver(id: made.id))

        change.typeText(slot: .name, text: "Den")

        #expect(change.save() == .sent)

        try await until("the new name") { line.showing.receivers?.rows.contains { $0.name == "Den" } == true }

        let kept = try String(contentsOf: bench.folder.appendingPathComponent("phone/printers.json"), encoding: .utf8)

        #expect(!typed.rawValue.contains(token))
        #expect(!kept.contains(token))
    }
}
