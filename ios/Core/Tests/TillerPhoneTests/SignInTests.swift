import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private let user = "anna"
private let password = "a long enough password"

private struct UnreadableCredentialStore: CredentialKeeping {
    let wasWritten = Guarded(false)

    func readResult(id: String) -> CredentialRead {
        wasWritten.with { $0 } ? .absent : .unreadable
    }

    func write(_ credential: String?, id: String) -> Bool {
        wasWritten.with { $0 = true }

        return true
    }
}

@MainActor
struct SignInTests {
    @Test func `a sign-in is kept and given to the next line, which is ready without a login`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        let credentials = MemoryCredentialStore()
        let folder = bench.folder.appendingPathComponent("phone")
        let desk = Desk(folder: folder, credentials: credentials)

        let id = try await signedIn(desk, at: bench)

        try await until("the kept sign-in") { credentials.read(id: id) != nil }

        let again = Desk(folder: folder, credentials: credentials)

        again.comesToTheFront()

        try await until("a printer that is ready") { again.line?.showing.standing.headline == "Ready" }

        #expect(again.line?.showing.signIn.isAsked == false)
    }

    @Test func `a sign-in is forgotten when its printer is removed`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        let credentials = MemoryCredentialStore()
        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: credentials)
        let id = try await signedIn(desk, at: bench)

        try await until("the kept sign-in") { credentials.read(id: id) != nil }

        let line = try #require(desk.line)

        desk.remove(try #require(desk.kept.printers.first))
        desk.hear(line, .credential)

        try await untilTheKeepingThreadHasCaughtUp(desk)

        #expect(credentials.read(id: id) == nil)
    }

    @Test func `a sign-in is forgotten when its printer changes address`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        let credentials = MemoryCredentialStore()
        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: credentials)
        let id = try await signedIn(desk, at: bench)

        try await until("the kept sign-in") { credentials.read(id: id) != nil }

        let line = try #require(desk.line)
        let printer = try #require(desk.kept.printers.first)

        desk.change(SavedPrinter(id: id, name: printer.name, address: "elsewhere.invalid"))
        desk.hear(line, .credential)

        try await untilTheKeepingThreadHasCaughtUp(desk)

        #expect(credentials.read(id: id) == nil)
    }

    @Test func `a kept text that is no sign-in is forgotten and said`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        let credentials = MemoryCredentialStore()
        let folder = bench.folder.appendingPathComponent("phone")
        let first = Desk(folder: folder, credentials: credentials)

        first.add(name: "Shed", address: bench.address, authority: nil)

        try await until("the line") { first.line != nil }
        try await untilTheKeepingThreadHasCaughtUp(first)

        let id = try #require(first.kept.printers.first?.id)

        #expect(credentials.write("hunter2", id: id))

        let desk = Desk(folder: folder, credentials: credentials)

        try await until("the line") { desk.line != nil }

        #expect(desk.line?.troubleOfSignIn == keptSignInWords().unreadable)

        try await untilTheKeepingThreadHasCaughtUp(desk)

        #expect(credentials.read(id: id) == nil)
    }

    @Test func `a store that cannot be read leads to signing in, in words`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        let credentials = UnreadableCredentialStore()
        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: credentials)

        desk.comesToTheFront()
        desk.add(name: "Shed", address: bench.address, authority: nil)

        try await until("the wall") { desk.line?.showing.signIn.isAsked == true }

        #expect(desk.line?.troubleOfSignIn == keptSignInWords().unreadable)
        #expect(credentials.wasWritten.with { $0 })
    }

    @Test func `two printers keep sign-ins of their own, also when switched at once`() async throws {
        let shed = try await locked()
        let barn = try await locked()

        defer {
            shed.end()
            barn.end()
        }

        let credentials = MemoryCredentialStore()
        let desk = Desk(folder: shed.folder.appendingPathComponent("phone"), credentials: credentials)

        let first = try await signedIn(desk, at: shed)
        let second = try await signedIn(desk, at: barn)

        desk.open(try #require(desk.kept.printers.first))

        try await until("the first printer again") { desk.line?.showing.standing.headline == "Ready" }
        try await untilTheKeepingThreadHasCaughtUp(desk)

        let one = try #require(credentials.read(id: first))
        let other = try #require(credentials.read(id: second))

        #expect(one != other)
        #expect(desk.line?.showing.signIn.isAsked == false)
    }

    @Test func `a film of a protected printer comes`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        try bench.keepAFilm("print.mp4", "a film")

        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: MemoryCredentialStore())

        _ = try await signedIn(desk, at: bench)

        let line = try #require(desk.line)
        let place = ShownAddress(address: "/server/files/timelapse/print.mp4", isAtThePrinter: true)
        let file = bench.folder.appendingPathComponent("fetched.mp4")

        #expect(await line.pictures.keep(place, in: file))
        #expect(try Data(contentsOf: file) == Data("a film".utf8))
        #expect(await line.pictures.bytes(of: place) == Data("a film".utf8))
        #expect(!(await line.pictures.keep(place, in: file, atMost: 3)))
        #expect(!FileManager.default.fileExists(atPath: file.path))
    }

    @Test func `a log of a protected printer is fetched by the app`() async throws {
        let bench = try await Bench(forcingLogins: true, logContents: "the protected log")

        try await bench.addUser(user, password: password)

        defer { bench.end() }

        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: MemoryCredentialStore())

        _ = try await signedIn(desk, at: bench)

        let line = try #require(desk.line)

        line.ask { $0.readMachine() }

        try await until("the log") { line.showing.machine.logs?.rows.isEmpty == false }

        let log = try #require(line.showing.machine.logs?.rows.first)

        line.logs.open(log)

        try await until("the fetched log") { line.logs.file != nil }

        let file = try #require(line.logs.file)

        #expect(try Data(contentsOf: file) == Data("the protected log".utf8))
    }

    @Test func `a file of a protected printer is seen in the viewer`() async throws {
        let bench = try await locked()

        defer { bench.end() }

        try bench.write("two.gcode", "G28\nG1 X0 Y0 Z0.2 F3000\nG1 X20 E1\nG1 Z0.4\nG1 X0 E2\n")

        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: MemoryCredentialStore())

        _ = try await signedIn(desk, at: bench)

        let viewing = try #require(desk.line).viewing

        viewing.view("gcodes/two.gcode")

        try await until("the layers") { viewing.page?.layers == 2 }
    }

    private func locked() async throws -> Bench {
        let bench = try await Bench(forcingLogins: true)

        try await bench.addUser(user, password: password)

        return bench
    }

    private func signedIn(_ desk: Desk, at bench: Bench) async throws -> String {
        desk.comesToTheFront()
        desk.add(name: "Shed", address: bench.address, authority: nil)

        let id = try #require(desk.kept.open)

        try await until("the wall") { desk.line?.saved.id == id && desk.line?.showing.signIn.isAsked == true }

        try #require(desk.line).printer.signIn(name: user, password: password, source: nil)

        try await until("a printer that is ready") { desk.line?.showing.standing.headline == "Ready" }

        return id
    }

    private func untilTheKeepingThreadHasCaughtUp(_ desk: Desk) async throws {
        let isCaughtUp = Guarded(false)

        desk.afterWhatIsBeingKept { isCaughtUp.with { $0 = true } }

        try await until("the keeping thread") { isCaughtUp.with { $0 } }
    }
}
