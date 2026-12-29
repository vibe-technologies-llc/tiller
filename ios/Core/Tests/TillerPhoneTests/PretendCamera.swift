import Foundation

@testable import TillerPhone

#if canImport(Glibc)
    import Glibc
#else
    import Darwin
#endif

final class PretendCamera: Sendable {
    struct Seen {
        var streamsAsked = 0
        var streamsOpen = 0
        var framesSent = 0
        var stillsAsked = 0
    }

    static let firstStill = 1_000_000

    let seen = Guarded(Seen())

    private let listening: Listening
    private let streams: Bool

    var stream: String {
        "http://127.0.0.1:\(listening.port)/?action=stream"
    }

    var still: String {
        "http://127.0.0.1:\(listening.port)/?action=snapshot"
    }

    init(streams: Bool = true) throws {
        let listening = try Listening()

        self.listening = listening
        self.streams = streams

        Thread.detachNewThread { [seen] in
            while let caller = listening.take() {
                Thread.detachNewThread {
                    Self.serve(caller, streams: streams, seen: seen)
                    close(caller)
                }
            }
        }
    }

    func end() {
        listening.end()
    }

    static func picture(_ number: Int) -> [UInt8] {
        [0xFF, 0xD8] + withUnsafeBytes(of: UInt32(number).bigEndian, Array.init) + [0xFF, 0xD9]
    }

    static func number(of data: Data) -> Int {
        data.dropFirst(2).prefix(4).reduce(0) { $0 << 8 | Int($1) }
    }

    private static func serve(_ caller: Int32, streams: Bool, seen: Guarded<Seen>) {
        var piece = [UInt8](repeating: 0, count: 4096)
        var request: [UInt8] = []

        while !String(decoding: request, as: UTF8.self).contains("\r\n\r\n") {
            let count = recv(caller, &piece, piece.count, 0)

            guard count > 0 else { return }

            request += piece.prefix(count)
        }

        let asked = String(decoding: request, as: UTF8.self)

        if asked.contains("action=snapshot") {
            let number = seen.with { seen in
                seen.stillsAsked += 1

                return firstStill + seen.stillsAsked
            }

            let body = picture(number)
            let head =
                "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: \(body.count)\r\n"
                + "Connection: close\r\n\r\n"

            _ = Listening.say(Array(head.utf8) + body, to: caller)
            return
        }

        seen.with { $0.streamsAsked += 1 }

        guard streams else {
            _ = Listening.say(Array("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".utf8), to: caller)
            return
        }

        seen.with { $0.streamsOpen += 1 }
        flow(to: caller, seen: seen)
        seen.with { $0.streamsOpen -= 1 }
    }

    private static func flow(to caller: Int32, seen: Guarded<Seen>) {
        let head =
            "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=frame\r\nConnection: close\r\n\r\n"

        var isHeard = Listening.say(Array(head.utf8), to: caller)
        var byte: UInt8 = 0

        while isHeard && recv(caller, &byte, 1, Int32(MSG_DONTWAIT)) != 0 {
            let number = seen.with { seen in
                seen.framesSent += 1

                return seen.framesSent
            }
            let body = picture(number)
            let part = "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: \(body.count)\r\n\r\n"

            isHeard = Listening.say(Array(part.utf8) + body + Array("\r\n".utf8), to: caller)
            usleep(10_000)
        }
    }
}
