import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private let user = "owner"
private let password = "a long password"
private let lost = "The connection broke before the whole file was there."

@MainActor
private struct Phone {
    let bench: Bench
    let desk: Desk
    let line: Line
    let documents: URL
    let unfinished: URL

    var transfers: Transfers {
        line.transfers
    }

    var row: ShownTransferRow? {
        transfers.shown.rows.first
    }

    var words: [String] {
        transfers.shown.rows.map(\.words)
    }

    func keep(_ bytes: Data, as path: String) throws {
        let file = documents.appendingPathComponent(path)

        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try bytes.write(to: file)
    }

    func halfWritten() -> [String] {
        (try? FileManager.default.contentsOfDirectory(atPath: unfinished.path)) ?? []
    }

    func printers(_ name: String) -> URL {
        bench.folder.appendingPathComponent("data/gcodes/\(name)")
    }

    func onThePrinter() -> [String] {
        let there = (try? FileManager.default.contentsOfDirectory(atPath: printers("").path)) ?? []

        return there.filter { !$0.hasPrefix(".") }.sorted()
    }

    func untilItIsOver(_ rows: Int = 1) async throws {
        try await until("the end of the upload", seen: { "\(transfers.shown.rows)" }) {
            transfers.shown.rows.count == rows && !transfers.shown.isBusy
        }
    }

    func untilNothingIsHalfWritten() async throws {
        try await until("nothing half written", seen: { "\(halfWritten())" }) { halfWritten().isEmpty }
    }

    func untilTheFolderIsRead() async throws {
        line.ask { try? $0.openFolder(folder: "gcodes") }

        try await until("the folder") { line.showing.files != nil }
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

    let ready = Phone(
        bench: bench,
        desk: desk,
        line: try #require(desk.line),
        documents: folder.appendingPathComponent("downloads"),
        unfinished: folder.appendingPathComponent("unfinished")
    )

    try await ready.untilTheFolderIsRead()

    return ready
}

private func bytes(_ count: Int) -> Data {
    Data((0..<count).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ $0 / 251) })
}

private func reply(_ status: String, _ body: String = "") -> Data {
    Data("HTTP/1.1 \(status)\r\nContent-Length: \(body.utf8.count)\r\nConnection: close\r\n\r\n\(body)".utf8)
}

private func largeFile(_ megabytes: Int, at url: URL) throws {
    #expect(FileManager.default.createFile(atPath: url.path, contents: nil))

    let file = try FileHandle(forWritingTo: url)

    try file.truncate(atOffset: UInt64(megabytes) * 1024 * 1024)
    try file.close()
}

private func memoryInUse() throws -> Int {
    let status = try String(contentsOfFile: "/proc/self/status", encoding: .utf8)
    let line = try #require(status.split(whereSeparator: \.isNewline).first { $0.hasPrefix("VmRSS:") })

    return try #require(Int(line.split(whereSeparator: \.isWhitespace)[1]))
}

@MainActor
struct UploadTests {
    @Test func `a file arrives byte for byte in the open folder and can then be printed`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)
        let original = bytes(3_000_000)

        try FileManager.default.createDirectory(at: phone.printers("parts"), withIntermediateDirectories: true)
        try phone.keep(original, as: "old/My \"boat\" é.gcode")

        phone.transfers.upload(["old/My \"boat\" é.gcode"], into: "gcodes/parts")
        try await phone.untilItIsOver()

        #expect(phone.row?.words.hasPrefix("Uploaded, ") == true, "\(phone.words)")
        let arrived = try FileManager.default.contentsOfDirectory(atPath: phone.printers("parts").path)
        let name = try #require(arrived.first { $0.hasSuffix(".gcode") })

        #expect(try Data(contentsOf: phone.printers("parts/\(name)")) == original)
        #expect(try Data(contentsOf: phone.documents.appendingPathComponent("old/My \"boat\" é.gcode")) == original)
        try await phone.untilNothingIsHalfWritten()
        try await until("the print button", seen: { "\(phone.transfers.shown.rows)" }) {
            phone.row?.print != nil
        }
    }

    @Test(arguments: [false, true])
    func `three go up one after another in the order chosen, also with a login`(isProtected: Bool) async throws {
        let bench = try await Bench(forcingLogins: isProtected)

        defer { bench.end() }

        if isProtected {
            try await bench.addUser(user, password: password)
        }

        let phone = try await phone(on: bench, signedIn: isProtected)
        let names = ["c.gcode", "a.gcode", "b.gcode"]

        for name in names {
            try phone.keep(Data("G28 ; \(name)\n".utf8), as: name)
        }

        var mostAtOnce = 0

        phone.transfers.upload(names, into: "gcodes")

        try await until("all of them", seen: { "\(phone.transfers.shown.rows)" }) {
            let rows = phone.transfers.shown.rows

            mostAtOnce = max(mostAtOnce, rows.filter { $0.fraction != nil }.count)

            return rows.count == 3 && !phone.transfers.shown.isBusy
        }

        #expect(mostAtOnce <= 1)
        #expect(phone.transfers.shown.rows.map(\.name) == names)
        #expect(phone.words.allSatisfy { $0.hasPrefix("Uploaded, ") }, "\(phone.words)")

        let changed = try names.map { name in
            try #require(
                FileManager.default.attributesOfItem(atPath: phone.printers(name).path)[.modificationDate] as? Date)
        }

        #expect(changed == changed.sorted())
        #expect(try Data(contentsOf: phone.printers("b.gcode")) == Data("G28 ; b.gcode\n".utf8))
    }

    @Test(arguments: [true, false])
    func `a name that is taken asks and either answer does what it says`(isAgreed: Bool) async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("cube.gcode", "G28 ; old\n")

        let phone = try await phone(on: bench)

        try phone.keep(Data("G28 ; new\n".utf8), as: "cube.gcode")
        phone.transfers.upload(["cube.gcode"], into: "gcodes")

        try await until("the question", seen: { "\(phone.transfers.shown.rows)" }) {
            phone.transfers.question != nil
        }

        #expect(phone.transfers.question?.title == "Replace cube.gcode in G-codes?")
        #expect(try Data(contentsOf: phone.printers("cube.gcode")) == Data("G28 ; old\n".utf8))

        phone.transfers.answer(isAgreed: isAgreed)
        try await phone.untilItIsOver()

        #expect(phone.transfers.question == nil)
        #expect(try Data(contentsOf: phone.printers("cube.gcode")) == Data("G28 ; \(isAgreed ? "new" : "old")\n".utf8))
        #expect(isAgreed ? phone.row?.words.hasPrefix("Uploaded, ") == true : phone.row?.words == "Called off")
    }

    @Test func `the request says its length and follows nobody elsewhere`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(
            saying: reply("302 Found\r\nLocation: http://127.0.0.1:1/"), thenHangsUp: true, afterHearing: .endingWith("--\r\n"))

        defer { server.end() }

        let phone = try await phone(on: bench)

        try phone.keep(Data("G28\n".utf8), as: "a.gcode")
        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.upload(["a.gcode"], into: "gcodes")
        try await phone.untilItIsOver()

        let heard = server.firstHeard.with { $0 }.lowercased()

        #expect(heard.hasPrefix("post "), "\(heard)")
        #expect(heard.contains("content-length: "), "\(heard)")
        #expect(!heard.contains("transfer-encoding"), "\(heard)")
        #expect(phone.row?.words == "The server refused it with status 302.")
        try await phone.untilNothingIsHalfWritten()
    }

    @Test func `what the server says to a refusal is shown in its words`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)
        let noFolder = Data("G28 ; a file where the folder should be\n".utf8)

        try noFolder.write(to: phone.printers("taken"))
        try phone.keep(Data("G28\n".utf8), as: "a.gcode")
        phone.transfers.upload(["a.gcode"], into: "gcodes/taken")
        try await phone.untilItIsOver()

        let row = try #require(phone.row)

        #expect(row.tone == .danger)
        #expect(row.words.localizedCaseInsensitiveContains("directory"), "\(row.words)")
        #expect(try Data(contentsOf: phone.printers("taken")) == noFolder)
        try await phone.untilNothingIsHalfWritten()
    }

    @Test func `one called off in the middle stops and leaves nothing`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data(), thenHangsUp: false, afterHearing: .bytes(1024 * 1024))

        defer { server.end() }

        let phone = try await phone(on: bench)

        try largeFile(64, at: phone.documents.appendingPathComponentMaking("big.gcode"))
        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.upload(["big.gcode"], into: "gcodes")

        try await until("part of it sent", seen: { "\(phone.words)" }) { server.heard.with { $0 } }

        #expect(phone.transfers.stopping()?.title == "Stop moving big.gcode?")

        phone.transfers.callOff(try #require(phone.row).id)

        #expect(phone.row?.words == "Called off")
        try await phone.untilNothingIsHalfWritten()
        #expect(phone.onThePrinter().isEmpty)
    }

    @Test func `a lost connection is said`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data(), thenHangsUp: true, afterHearing: .bytes(1024 * 1024))

        defer { server.end() }

        let phone = try await phone(on: bench)

        try largeFile(16, at: phone.documents.appendingPathComponentMaking("big.gcode"))
        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.upload(["big.gcode"], into: "gcodes")
        try await phone.untilItIsOver()

        #expect(phone.row?.words == lost)
        try await phone.untilNothingIsHalfWritten()
    }

    @Test func `the connection closing in the background ends the one sending and those waiting`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data(), thenHangsUp: false, afterHearing: .bytes(1024 * 1024))

        defer { server.end() }

        let phone = try await phone(on: bench)

        try largeFile(64, at: phone.documents.appendingPathComponentMaking("big.gcode"))
        try phone.keep(Data("G28\n".utf8), as: "next.gcode")
        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.upload(["big.gcode", "next.gcode"], into: "gcodes")

        try await until("part of it sent") { server.heard.with { $0 } }

        phone.desk.goesToTheBack()

        #expect(phone.words == [lost, lost])
        #expect(phone.transfers.stopping() == nil)
        try await phone.untilNothingIsHalfWritten()
    }

    @Test func `leaving a printer asks while files wait and then ends them`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let server = try SmallServer(saying: Data(), thenHangsUp: false, afterHearing: .bytes(1024 * 1024))

        defer { server.end() }

        let phone = try await phone(on: bench)
        let shed = try #require(phone.desk.kept.printers.first)

        try largeFile(64, at: phone.documents.appendingPathComponentMaking("big.gcode"))
        try phone.keep(Data("G28\n".utf8), as: "next.gcode")
        phone.transfers.addressToCarry = { [address = server.address] _ in address }
        phone.transfers.upload(["big.gcode", "next.gcode"], into: "gcodes")

        try await until("part of it sent") { server.heard.with { $0 } }

        phone.desk.remove(shed)

        #expect(phone.desk.leaving?.title == "Stop moving 2 files?", "\(String(describing: phone.desk.leaving))")

        phone.desk.leaveAnyway()

        #expect(phone.desk.kept.printers.isEmpty)
        #expect(phone.words == [lost, lost])
        try await phone.untilNothingIsHalfWritten()
    }

    @Test func `a file that vanished is said and nothing is sent`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)

        phone.transfers.upload(["gone.gcode"], into: "gcodes")
        try await phone.untilItIsOver()

        #expect(phone.row?.words == "The phone could not read the file.")
        #expect(phone.onThePrinter().isEmpty)
        try await phone.untilNothingIsHalfWritten()
    }

    @Test(.disabled(if: geteuid() == 0, "root reads every file"))
    func `a file that cannot be read is said and nothing is sent`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)

        try phone.keep(Data("G28\n".utf8), as: "locked.gcode")
        try FileManager.default.setAttributes(
            [.posixPermissions: 0], ofItemAtPath: phone.documents.appendingPathComponent("locked.gcode").path)

        phone.transfers.upload(["locked.gcode"], into: "gcodes")
        try await phone.untilItIsOver()

        #expect(phone.row?.words == "The phone could not read the whole file.")
        #expect(phone.onThePrinter().isEmpty)
        try await phone.untilNothingIsHalfWritten()
    }

    @Test func `one that waits and vanishes is said when its turn comes`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("b.gcode", "G28 ; old\n")

        let phone = try await phone(on: bench)

        try phone.keep(Data("G28\n".utf8), as: "b.gcode")
        phone.transfers.upload(["b.gcode"], into: "gcodes")

        try await until("the question") { phone.transfers.question != nil }

        try FileManager.default.removeItem(at: phone.documents.appendingPathComponent("b.gcode"))
        phone.transfers.answer(isAgreed: true)
        try await phone.untilItIsOver()

        #expect(phone.row?.words == "The phone could not read the whole file.")
        #expect(try Data(contentsOf: phone.printers("b.gcode")) == Data("G28 ; old\n".utf8))
    }

    @Test func `no room for the form is said`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)

        try phone.keep(Data("G28\n".utf8), as: "a.gcode")
        phone.transfers.freeSpace = { _ in 100 }
        phone.transfers.upload(["a.gcode"], into: "gcodes")
        try await phone.untilItIsOver()

        #expect(phone.row?.words == "The phone has no room to make the file ready to send.")
        #expect(phone.onThePrinter().isEmpty)
        #expect(phone.halfWritten().isEmpty)
    }

    @Test func `a large file goes up without the app growing by it`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)
        let asked = Int(ProcessInfo.processInfo.environment["TILLER_UPLOAD_MEGABYTES"] ?? "")
        let megabytes = asked ?? 128
        let mostGrowth = asked == nil ? 96 : 30
        let source = try phone.documents.appendingPathComponentMaking("big.gcode")

        try largeFile(megabytes, at: source)

        let before = try memoryInUse()
        var most = before

        phone.transfers.upload(["big.gcode"], into: "gcodes")

        try await until("the large file", within: .seconds(120), seen: { "\(phone.words)" }) {
            most = max(most, (try? memoryInUse()) ?? 0)

            return phone.row != nil && !phone.transfers.shown.isBusy
        }

        print("upload of \(megabytes) MiB grew the process by \((most - before) / 1024) MiB")

        #expect(phone.row?.words.hasPrefix("Uploaded, ") == true, "\(phone.words)")
        #expect(
            try FileManager.default.attributesOfItem(atPath: phone.printers("big.gcode").path)[.size] as? Int
                == megabytes * 1024 * 1024)
        #expect(most - before < mostGrowth * 1024)
    }

    @Test func `the app's folder is listed newest first with what is below and without what is hidden`() throws {
        let folder = try aFolderOfItsOwn()

        defer { try? FileManager.default.removeItem(at: folder) }

        let phone = DownloadFolder(
            documents: folder.appendingPathComponent("documents"),
            unfinished: folder.appendingPathComponent("documents/unfinished")
        )
        let outside = folder.appendingPathComponent("outside")

        for (path, age) in [
            ("old.gcode", 300), ("parts/deep/new.gcode", 1), ("parts/middle.stl", 100), (".hidden", 1),
            (".trash/gone.gcode", 1), ("unfinished/half.part", 1),
        ] {
            let file = try phone.documents.appendingPathComponentMaking(path)

            try Data(path.utf8).write(to: file)
            try FileManager.default.setAttributes(
                [.modificationDate: Date(timeIntervalSinceNow: -Double(age))], ofItemAtPath: file.path)
        }

        try FileManager.default.createDirectory(at: outside, withIntermediateDirectories: true)
        try Data("secret".utf8).write(to: outside.appendingPathComponent("secret.gcode"))
        try FileManager.default.createSymbolicLink(
            at: phone.documents.appendingPathComponent("away"), withDestinationURL: outside)
        try FileManager.default.createSymbolicLink(
            at: phone.documents.appendingPathComponent("link.gcode"),
            withDestinationURL: outside.appendingPathComponent("secret.gcode"))

        let found = phone.listed()

        #expect(found.map(\.path) == ["parts/deep/new.gcode", "parts/middle.stl", "old.gcode"])
        #expect(found.map(\.folder) == ["parts/deep", "parts", ""])
        #expect(found.map(\.size) == [20, 16, 9])
        #expect(phone.regularFile(at: "away/secret.gcode") == nil)
        #expect(phone.regularFile(at: "link.gcode") == nil)
        #expect(phone.regularFile(at: "../outside/secret.gcode") == nil)
        #expect(phone.regularFile(at: "parts") == nil)
    }

    @Test func `a file opened from another app is copied under a free name made safe`() throws {
        let folder = try aFolderOfItsOwn()

        defer { try? FileManager.default.removeItem(at: folder) }

        let phone = DownloadFolder(
            documents: folder.appendingPathComponent("documents"),
            unfinished: folder.appendingPathComponent("unfinished")
        )
        let theirs = try folder.appendingPathComponent("theirs").appendingPathComponentMaking(".se:cret.gcode")
        let inbox = try phone.documents.appendingPathComponentMaking("Inbox/mail.gcode")
        let own = try phone.documents.appendingPathComponentMaking("parts/own.gcode")

        try Data("G28\n".utf8).write(to: theirs)
        try Data("G1\n".utf8).write(to: inbox)
        try Data("G2\n".utf8).write(to: own)
        try FileManager.default.setAttributes(
            [.modificationDate: Date(timeIntervalSince1970: 0)], ofItemAtPath: theirs.path)

        #expect(try phone.takeIn(theirs) == "se-cret.gcode")
        #expect(try phone.takeIn(theirs) == "se-cret 2.gcode")
        #expect(try phone.takeIn(own) == "parts/own.gcode")
        #expect(try phone.takeIn(inbox) == "mail.gcode")
        #expect(throws: (any Error).self) { try phone.takeIn(folder) }
        #expect(throws: (any Error).self) { try phone.takeIn(folder.appendingPathComponent("nothing")) }

        #expect(!FileManager.default.fileExists(atPath: inbox.path))
        #expect(try Data(contentsOf: theirs) == Data("G28\n".utf8))
        #expect(phone.listed().map(\.path).first != "parts/own.gcode")
        #expect((try FileManager.default.contentsOfDirectory(atPath: phone.unfinished.path)).isEmpty)
    }

    @Test func `opening a file from another app sends nothing`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let phone = try await phone(on: bench)
        let theirs = bench.folder.appendingPathComponent("theirs.gcode")

        try Data("G28\n".utf8).write(to: theirs)
        phone.desk.takeIn(theirs)

        try await until("the file taken in") { phone.desk.arrived?.paths == ["theirs.gcode"] }

        try await Task.sleep(for: .milliseconds(500))

        #expect(phone.transfers.shown.rows.isEmpty)
        #expect(phone.onThePrinter().isEmpty)

        phone.desk.takeIn(bench.folder.appendingPathComponent("nothing"))

        try await until("the trouble") { phone.desk.arrived?.trouble != nil }

        #expect(phone.desk.arrived?.trouble == "tiller could not read a file that was opened with it.")

        phone.desk.forgetTheArrived()

        #expect(phone.desk.arrived == nil)
    }
}

private extension URL {
    func appendingPathComponentMaking(_ path: String) throws -> URL {
        let file = appendingPathComponent(path)

        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)

        return file
    }
}
