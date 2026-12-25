import Foundation
import Testing

@testable import TillerPhone

struct CredentialStoreTests {
    @Test func `the memory credential store keeps and forgets only its credential`() {
        let store = MemoryCredentialStore()

        #expect(store.read(id: "shed") == nil)
        #expect(store.write("kept", id: "shed"))
        #expect(store.read(id: "shed") == "kept")
        #expect(store.write(nil, id: "shed"))
        #expect(store.read(id: "shed") == nil)
    }

    @MainActor @Test func `the desk forgets a credential when a printer is removed`() async throws {
        let folder = try aFolderOfItsOwn()
        defer { try? FileManager.default.removeItem(at: folder) }
        let credentials = MemoryCredentialStore()
        let desk = Desk(folder: folder, credentials: credentials)

        desk.add(name: "Shed", address: "shed.local", authority: nil)
        let printer = try #require(desk.kept.printers.first)
        #expect(credentials.write("kept", id: printer.id))

        desk.remove(printer)

        try await until("the removed credential", { credentials.read(id: printer.id) == nil })
    }

    @MainActor @Test func `the desk forgets a credential when a printer address changes`() async throws {
        let folder = try aFolderOfItsOwn()
        defer { try? FileManager.default.removeItem(at: folder) }
        let credentials = MemoryCredentialStore()
        let desk = Desk(folder: folder, credentials: credentials)

        desk.add(name: "Shed", address: "shed.local", authority: nil)
        let printer = try #require(desk.kept.printers.first)
        #expect(credentials.write("kept", id: printer.id))

        desk.change(
            SavedPrinter(
                id: printer.id,
                name: printer.name,
                address: "new-shed.local",
                likeness: printer.likeness,
                authority: printer.authority))

        try await until("the changed credential", { credentials.read(id: printer.id) == nil })
    }
}
