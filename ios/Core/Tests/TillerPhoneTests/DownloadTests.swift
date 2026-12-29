import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private let user = "owner"
private let password = "a long password"

@MainActor
private struct Phone {
    let bench: Bench
    let desk: Desk
    let line: Line
    let downloads: URL
    let unfinished: URL

    var transfers: Transfers {
        line.transfers
    }

    var row: ShownTransferRow? {
        transfers.shown.rows.first
    }

    func arrived() throws -> [String] {
        let there = try? FileManager.default.contentsOfDirectory(atPath: downloads.path)

        return (there ?? []).sorted()
    }

    func halfWritten() -> [String] {
        (try? FileManager.default.contentsOfDirectory(atPath: unfinished.path)) ?? []
    }

    func untilTheFilesAre(_ count: Int) async throws {
        line.ask { try? $0.openFolder(folder: "gcodes") }

        try await until("the files", seen: { "\(String(describing: line.showing.files?.rows.map(\.path)))" }) {
            line.showing.files?.rows.count == count
        }
    }

    func untilItIsOver(_ rows: Int = 1) async throws {
        try await until("the end of the download", seen: { "\(transfers.shown.rows)" }) {
            transfers.shown.rows.count == rows && !transfers.shown.isBusy
        }
    }
}

@MainActor
private func phone(on bench: Bench, signedIn: Bool = false) async throws -> Phone {
    let folder = bench.folder.appendingPathComponent("phone")
    let desk = Desk(folder: folder, credentials: MemoryCredentialStore())

    desk.comesToTheFront()
    desk.add(name: "Shed", address: bench.address, authority: nil)

    if signedIn {
        try await until("the wall") { desk.line?.showing.signIn.isAsked == true }

        try #require(desk.line).printer.signIn(name: user, password: password, source: nil)
    }

    try await until("a printer that is ready") { desk.line?.showing.standing.headline == "Ready" }

    return Phone(
        bench: bench,
        desk: desk,
        line: try #require(desk.line),
        downloads: folder.appendingPathComponent("downloads"),
        unfinished: folder.appendingPathComponent("unfinished")
    )
}

private func bytes(_ count: Int) -> Data {
    Data((0..<count).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ $0 / 251) })
}

private func unzip(_ arguments: [String]) throws -> Data {
    let program = Process()
    let said = Pipe()

    program.executableURL = URL(fileURLWithPath: "/usr/bin/unzip")
    program.arguments = arguments
    program.standardOutput = said
    try program.run()

    let data = said.fileHandleForReading.readDataToEndOfFile()

    program.waitUntilExit()

    #expect(program.terminationStatus == 0)

    return data
}

private func inside(_ archive: URL) throws -> [String: String] {
    let names = String(decoding: try unzip(["-Z1", archive.path]), as: UTF8.self)
        .split(whereSeparator: \.isNewline)
        .map(String.init)

    return try Dictionary(
        uniqueKeysWithValues: names.filter { !$0.hasSuffix("/") }.map { name in
            (name, String(decoding: try unzip(["-p", archive.path, name]), as: UTF8.self))
        }
    )
}

private func head(_ fields: String) -> String {
    "HTTP/1.1 200 OK\r\n\(fields)\r\nConnection: close\r\n\r\n"
}

private func put(_ bytes: Data, at name: String, in bench: Bench) throws {
    let file = bench.folder.appendingPathComponent("data/gcodes/\(name)")

    try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    try bytes.write(to: file)
}

@MainActor
struct DownloadTests {
    @Test func `one file arrives byte for byte and a taken name gets a number`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let original = bytes(3_000_000)

        try put(original, at: "benchy.gcode", in: bench)

        let phone = try await phone(on: bench)

        try await phone.untilTheFilesAre(1)

        phone.transfers.download(["gcodes/benchy.gcode"])
        try await phone.untilItIsOver()

        let first = try #require(phone.row)

        #expect(first.words.hasPrefix("Downloaded, "))
        #expect(phone.transfers.savedAs[first.id] == "benchy.gcode")
        #expect(try Data(contentsOf: phone.downloads.appendingPathComponent("benchy.gcode")) == original)

        try Data("kept".utf8).write(to: phone.downloads.appendingPathComponent("benchy.gcode"))

        phone.transfers.download(["gcodes/benchy.gcode"])
        phone.transfers.download(["gcodes/benchy.gcode"])
        try await phone.untilItIsOver(3)

        #expect(try phone.arrived() == ["benchy 2.gcode", "benchy 3.gcode", "benchy.gcode"])
        #expect(try Data(contentsOf: phone.downloads.appendingPathComponent("benchy.gcode")) == Data("kept".utf8))
        #expect(try Data(contentsOf: phone.downloads.appendingPathComponent("benchy 3.gcode")) == original)
        #expect(phone.halfWritten().isEmpty)

        phone.transfers.putAway()

        #expect(phone.transfers.shown.rows.isEmpty)
        #expect(phone.transfers.savedAs.isEmpty)
    }

    @Test(arguments: [false, true])
    func `a selection and a folder arrive as archives that open, also with a login`(isProtected: Bool) async throws {
        let bench = try await Bench(forcingLogins: isProtected)

        defer { bench.end() }

        if isProtected {
            try await bench.addUser(user, password: password)
        }

        try put(Data("G28\n".utf8), at: "cube.gcode", in: bench)
        try put(Data("G28 Z\n".utf8), at: "boat.gcode", in: bench)
        try put(Data("G1 Y5\n".utf8), at: "parts/clip.gcode", in: bench)

        let phone = try await phone(on: bench, signedIn: isProtected)

        try await phone.untilTheFilesAre(3)

        phone.transfers.download(["gcodes/cube.gcode", "gcodes/boat.gcode"])
        try await phone.untilItIsOver()

        let several = try #require(phone.row)
        let severalName = try #require(phone.transfers.savedAs[several.id])

        #expect(severalName.hasSuffix(".zip"))
        #expect(
            try inside(phone.downloads.appendingPathComponent(severalName))
                == ["gcodes/boat.gcode": "G28 Z\n", "gcodes/cube.gcode": "G28\n"])

        phone.transfers.putAway()
        phone.transfers.download(["gcodes/parts"])
        try await phone.untilItIsOver()

        let folder = try #require(phone.row)
        let folderName = try #require(phone.transfers.savedAs[folder.id])

        #expect(
            try inside(phone.downloads.appendingPathComponent(folderName)) == ["gcodes/parts/clip.gcode": "G1 Y5\n"])

        phone.transfers.putAway()
        phone.transfers.download(["gcodes/cube.gcode"])
        try await phone.untilItIsOver()

        #expect(try Data(contentsOf: phone.downloads.appendingPathComponent("cube.gcode")) == Data("G28\n".utf8))
        #expect(phone.halfWritten().isEmpty)
    }

    @Test func `one the server refuses leaves nothing and says why`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)

        phone.transfers.downloadFile("gcodes/never.gcode")
        try await phone.untilItIsOver()

        let row = try #require(phone.row)

        #expect(row.tone == .danger)
        #expect(row.words.localizedCaseInsensitiveContains("not found"), "\(row.words)")
        #expect(try phone.arrived().isEmpty)
        #expect(phone.halfWritten().isEmpty)
    }

    @Test func `one called off leaves nothing and says so`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data((head("Content-Length: 100") + "G28").utf8), thenHangsUp: false)

        defer { server.end() }

        try bench.write("slow.gcode", "G28\n")

        let phone = try await phone(on: bench)

        try await phone.untilTheFilesAre(1)

        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.download(["gcodes/slow.gcode"])

        try await until("the beginning of a file") { !phone.halfWritten().isEmpty }

        try await until("how far it is", seen: { "\(phone.transfers.shown.rows)" }) { phone.row?.fraction == 0.75 }

        #expect(try phone.arrived().isEmpty)
        #expect(phone.transfers.stopping()?.title == "Stop moving slow.gcode?")

        phone.transfers.callOff(try #require(phone.row).id)

        #expect(phone.row?.words == "Called off")

        try await until("nothing half written") { phone.halfWritten().isEmpty }

        #expect(try phone.arrived().isEmpty)
    }

    @Test(arguments: [
        head("Content-Length: 100") + "G28",
        head("Transfer-Encoding: chunked") + "3\r\nG28\r\n",
    ])
    func `one cut short leaves nothing and says why`(reply: String) async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data(reply.utf8), thenHangsUp: true)

        defer { server.end() }

        try bench.write("cut.gcode", "G28\n")

        let phone = try await phone(on: bench)

        try await phone.untilTheFilesAre(1)

        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.download(["gcodes/cut.gcode"])
        try await phone.untilItIsOver()

        #expect(phone.row?.words == "The connection broke before the whole file was there.")
        #expect(try phone.arrived().isEmpty)
        #expect(phone.halfWritten().isEmpty)
    }

    @Test func `the connection closing in the background ends a download in words`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data((head("Content-Length: 100") + "G28").utf8), thenHangsUp: false)

        defer { server.end() }

        try bench.write("slow.gcode", "G28\n")

        let phone = try await phone(on: bench)

        try await phone.untilTheFilesAre(1)

        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.download(["gcodes/slow.gcode"])

        try await until("the beginning of a file") { !phone.halfWritten().isEmpty }

        phone.desk.goesToTheBack()

        #expect(phone.row?.words == "The connection broke before the whole file was there.")

        try await until("nothing half written") { phone.halfWritten().isEmpty }

        #expect(try phone.arrived().isEmpty)
    }

    @Test func `leaving a printer asks while a file moves and then ends it`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data((head("Content-Length: 100") + "G28").utf8), thenHangsUp: false)

        defer { server.end() }

        try bench.write("slow.gcode", "G28\n")

        let phone = try await phone(on: bench)
        let shed = try #require(phone.desk.kept.printers.first)

        try await phone.untilTheFilesAre(1)

        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.download(["gcodes/slow.gcode"])

        try await until("the beginning of a file") { !phone.halfWritten().isEmpty }

        phone.desk.remove(shed)

        #expect(phone.desk.leaving?.title == "Stop moving slow.gcode?")
        #expect(phone.desk.kept.printers == [shed])

        phone.desk.keepTheTransfers()

        #expect(phone.desk.leaving == nil)
        #expect(phone.row?.canBeCalledOff == true)

        phone.desk.remove(shed)
        phone.desk.leaveAnyway()

        #expect(phone.desk.kept.printers.isEmpty)
        #expect(phone.row?.canBeCalledOff == false)

        try await until("nothing half written") { phone.halfWritten().isEmpty }

        #expect(try phone.arrived().isEmpty)
    }

    @Test func `a place that cannot be written is said`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("cube.gcode", "G28\n")

        let phone = try await phone(on: bench)

        try Data("in the way".utf8).write(to: phone.downloads)
        try await phone.untilTheFilesAre(1)

        phone.transfers.download(["gcodes/cube.gcode"])
        try await phone.untilItIsOver()

        #expect(phone.row?.words == "The phone could not write the file there.")
        #expect(phone.halfWritten().isEmpty)
    }

    @Test func `what was half written when the app was killed goes as it starts`() async throws {
        let folder = try aFolderOfItsOwn()

        defer { try? FileManager.default.removeItem(at: folder) }

        let unfinished = folder.appendingPathComponent("unfinished")
        let left = unfinished.appendingPathComponent("left.part")

        try FileManager.default.createDirectory(at: unfinished, withIntermediateDirectories: true)
        try Data("half".utf8).write(to: left)

        let desk = Desk(folder: folder, credentials: MemoryCredentialStore())

        try await until("the left one gone") { !FileManager.default.fileExists(atPath: left.path) }

        withExtendedLifetime(desk) {}
    }

    @Test(arguments: [
        ("../x", "x"),
        ("a/b/c.gcode", "c.gcode"),
        ("..\\..\\y.zip", "y.zip"),
        ("", "download"),
        ("..", "download"),
        ("/", "download"),
        (".hidden", "hidden"),
        ("a:b\u{0}\n.gcode", "a-b.gcode"),
    ])
    func `a name from a printer is one safe part of a path`(name: String, safe: String) {
        #expect(DownloadFolder.safeName(name) == safe)
    }

    @Test func `a strange name stays in the folder and a long one fits`() throws {
        let folder = try aFolderOfItsOwn()

        defer { try? FileManager.default.removeItem(at: folder) }

        let downloads = DownloadFolder(
            documents: folder.appendingPathComponent("documents"),
            unfinished: folder.appendingPathComponent("unfinished")
        )
        let long = String(repeating: "é", count: 300) + ".gcode"

        for name in ["../x", "../x", "", long, long] {
            let partial = try #require(downloads.startAPartial())
            let saved = try downloads.place(partial, as: name)

            #expect(saved.utf8.count < 255)
        }

        let there = try FileManager.default.contentsOfDirectory(atPath: downloads.documents.path).sorted()
        let beside = try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted()

        #expect(there.count == 5)
        #expect(there.contains("x") && there.contains("x 2") && there.contains("download"))
        #expect(there.filter { $0.hasSuffix(" 2.gcode") }.count == 1)
        #expect(beside == ["documents", "unfinished"])
    }

    @Test func `what was chosen is kept as text`() {
        var picked = PickedFiles()

        picked.toggle("gcodes/b")
        picked.toggle("gcodes/a")
        picked.toggle("gcodes/b")

        #expect(PickedFiles(rawValue: picked.rawValue) == PickedFiles(["gcodes/a"]))
        #expect(PickedFiles(rawValue: "nonsense") == nil)
    }
}
