import Foundation
import Testing

@testable import TillerPhone

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

enum BenchFault: Error {
    case programsUnknown
}

@MainActor
final class Bench {
    private(set) var address: String
    let folder: URL

    private static let untilTheTestIsOver = """
        exec > "$2/said" 2>&1
        "$1/tiller-sim" --socket "$2/klippy.sock" --gcodes "$2/data/gcodes" --speed 20 --longest-extrusion "$3" &
        printer=$!
        "$1/tillerd" --config "$2/tiller.toml" &
        server=$!
        read -r _
        kill -KILL "$printer" "$server"
        """

    private let programs = Process()
    private let isUnderWay = Pipe()

    init(forcingLogins: Bool = false, logContents: String? = nil, longestExtrusion: Double = 50) async throws {
        guard let built = ProcessInfo.processInfo.environment["TILLER_PROGRAMS"] else { throw BenchFault.programsUnknown }

        let folder = try aFolderOfItsOwn()
        let gcodes = folder.appendingPathComponent("data/gcodes")
        let configuration = folder.appendingPathComponent("tiller.toml")
        try FileManager.default.createDirectory(at: gcodes, withIntermediateDirectories: true)

        if let logContents {
            let logs = folder.appendingPathComponent("data/logs")
            try FileManager.default.createDirectory(at: logs, withIntermediateDirectories: true)
            try Data(logContents.utf8).write(to: logs.appendingPathComponent("klippy.log"))
        }
        try Data(
            """
            [server]
            address = "127.0.0.1"
            port = 0
            announce = false

            [klippy]
            socket = "\(folder.path)/klippy.sock"

            [files]
            data = "\(folder.path)/data"
            klipper = "\(folder.path)/klipper"

            [updates]
            system_packages = false

            [access]
            force_logins = \(forcingLogins)
            """.utf8
        ).write(to: configuration)

        self.folder = folder
        address = ""

        programs.executableURL = URL(fileURLWithPath: "/bin/sh")
        programs.arguments = ["-c", Self.untilTheTestIsOver, "sh", built, folder.path, "\(longestExtrusion)"]
        programs.standardInput = isUnderWay
        programs.standardOutput = FileHandle.nullDevice
        programs.standardError = FileHandle.nullDevice
        try programs.run()

        try await until("tillerd to choose a port", seen: { self.whatIsSeen() }) {
            self.addressFromTheLog() != nil
        }

        address = try #require(addressFromTheLog())

        let server = try #require(URL(string: "http://\(address)/server/info"))

        try await until("tillerd") { (try? Data(contentsOf: server)) != nil }
    }

    func addUser(_ name: String, password: String) async throws {
        let url = try #require(URL(string: "http://\(address)/access/user"))
        var request = URLRequest(url: url)

        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONSerialization.data(withJSONObject: ["username": name, "password": password])

        let (_, response) = try await URLSession.shared.data(for: request)

        #expect((response as? HTTPURLResponse)?.statusCode == 200)
    }

    func write(_ name: String, _ gcode: String) throws {
        try Data(gcode.utf8).write(to: folder.appendingPathComponent("data/gcodes/\(name)"))
    }

    func keepAFilm(_ name: String, _ bytes: String) throws {
        let films = folder.appendingPathComponent("data/timelapse")

        try FileManager.default.createDirectory(at: films, withIntermediateDirectories: true)
        try Data(bytes.utf8).write(to: films.appendingPathComponent(name))
    }

    func deskAtThePrinter() async throws -> Desk {
        let desk = Desk(folder: folder.appendingPathComponent("phone"))

        desk.comesToTheFront()
        desk.add(name: "Shed", address: address, authority: nil)

        try await until("a printer that is ready", seen: { self.whatIsSeen(by: desk) }) {
            desk.line?.showing.standing.headline == "Ready"
        }

        return desk
    }

    private func whatIsSeen() -> String {
        let said = (try? String(contentsOf: folder.appendingPathComponent("said"), encoding: .utf8)) ?? ""

        return """
            the app: no line
            the programs: \(programs.isRunning ? "running" : "ended with \(programs.terminationStatus)")
            the server: no address
            the programs said: \(said)
            """
    }

    private func addressFromTheLog() -> String? {
        let said = (try? String(contentsOf: folder.appendingPathComponent("said"), encoding: .utf8)) ?? ""

        return said
            .split(whereSeparator: \.isNewline)
            .filter { $0.contains("tillerd: listening ") }
            .compactMap { line in
                line.split(separator: " ")
                    .first(where: { $0.hasPrefix("address=") })
                    .map { String($0.dropFirst("address=".count)) }
            }
            .last
    }

    private func whatIsSeen(by desk: Desk) -> String {
        let server = URL(string: "http://\(address)/server/info").flatMap { try? Data(contentsOf: $0) }
        let answer = server.map { String(decoding: $0, as: UTF8.self) } ?? "no answer"
        let said = (try? String(contentsOf: folder.appendingPathComponent("said"), encoding: .utf8)) ?? ""

        return """
            the app: \(desk.line.map { "\($0.showing.standing), \($0.troubleOfConnecting ?? "no trouble")" } ?? "no line")
            the server: \(answer)
            the programs: \(said)
            """
    }

    func end() {
        try? isUnderWay.fileHandleForWriting.close()

        programs.waitUntilExit()
        try? FileManager.default.removeItem(at: folder)
    }
}
