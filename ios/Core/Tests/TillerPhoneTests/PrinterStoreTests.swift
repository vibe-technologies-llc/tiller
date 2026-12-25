import Foundation
import Testing

@testable import TillerPhone

final class PrinterStoreTests {
    private let folder: URL
    private let file: URL
    private let workshop = SavedPrinter(
        id: "a", name: "Workshop", address: "voron.local:7125", likeness: "likeness", authority: "authority")
    private let attic = SavedPrinter(id: "b", name: "Attic", address: "attic.local")

    init() throws {
        folder = try aFolderOfItsOwn()
        file = folder.appendingPathComponent("printers.json")
    }

    deinit {
        try? FileManager.default.removeItem(at: folder)
    }

    @Test func `nothing saved yet is an empty list that can be written`() {
        let store = PrinterStore(file)

        #expect(store.read() == Kept())
        #expect(store.write(Kept(printers: [attic])))
    }

    @Test func `what was saved comes back whole and leaves nothing beside it`() throws {
        let kept = Kept(printers: [workshop, attic], open: "b", look: "look")
        let store = PrinterStore(file)

        #expect(store.read() != nil)
        #expect(store.write(kept))
        #expect(store.write(kept))

        #expect(PrinterStore(file).read() == kept)
        #expect(try FileManager.default.contentsOfDirectory(atPath: folder.path) == ["printers.json"])
    }

    @Test func `a file of the first version keeps loading`() throws {
        try write(
            #"{"version": 1, "open": "b", "look": "", "printers": [{"id": "b", "name": "Attic", "address": "attic.local"}]}"#
        )

        #expect(PrinterStore(file).read() == Kept(printers: [attic], open: "b"))
    }

    @Test func `an older file is brought up to date step by step and written as the newest`() throws {
        let migrations = Migrations(steps: [
            { older in older.merging(["printers": older["machines"] ?? []]) { $1 } },
            { older in older.merging(["look": ""]) { $1 } },
        ])
        let store = PrinterStore(file, migrations: migrations)

        try write(
            #"{"version": 1, "open": "b", "machines": [{"id": "b", "name": "Attic", "address": "attic.local"}]}"#
        )

        let kept = try #require(store.read())

        #expect(kept == Kept(printers: [attic], open: "b"))
        #expect(store.write(kept))
        #expect(try versionWritten() == 3)
        #expect(PrinterStore(file, migrations: migrations).read() == kept)
    }

    @Test(arguments: [
        "", "{", "[]", #"{"version": 1}"#, #"{"version": 2, "printers": [], "look": ""}"#,
        #"{"version": 0, "printers": [], "look": ""}"#,
    ])
    func `a file that cannot be read is never written over`(text: String) throws {
        let store = PrinterStore(file)

        try write(text)

        #expect(store.read() == nil)
        #expect(!store.write(Kept(printers: [attic])))
        #expect(try String(contentsOf: file, encoding: .utf8) == text)
    }

    @Test func `starting anew puts the unread file aside and keeps every one of them`() throws {
        for text in ["one", "another"] {
            let store = PrinterStore(file)

            try write(text)

            #expect(store.read() == nil)
            #expect(store.putAsideWhatCannotBeRead())
            #expect(store.write(Kept()))
        }

        #expect(try String(contentsOf: folder.appendingPathComponent("printers.json.unread-1"), encoding: .utf8) == "one")
        #expect(
            try String(contentsOf: folder.appendingPathComponent("printers.json.unread-2"), encoding: .utf8) == "another")
        #expect(PrinterStore(file).read() == Kept())
    }

    @Test func `nothing is written before it was read`() throws {
        try write("kept")

        #expect(!PrinterStore(file).write(Kept()))
        #expect(try String(contentsOf: file, encoding: .utf8) == "kept")
    }

    private func write(_ text: String) throws {
        try Data(text.utf8).write(to: file)
    }

    private func versionWritten() throws -> Int? {
        let fields = try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? [String: Any]

        return fields?["version"] as? Int
    }
}
