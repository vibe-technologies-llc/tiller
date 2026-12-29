import Foundation

@testable import TillerPhone

#if canImport(Glibc)
    import Glibc
#else
    import Darwin
#endif

final class Relay: Sendable {
    private struct State {
        var isCut = false
        var held: [Int32] = []
    }

    private let listening: Listening
    private let state = Guarded(State())

    var address: String {
        "127.0.0.1:\(listening.port)"
    }

    init(to address: String) throws {
        let listening = try Listening()
        let port = try UInt16(address.split(separator: ":").last.map(String.init) ?? "", format: .number)

        self.listening = listening

        Thread.detachNewThread { [state] in
            while let caller = listening.take() {
                guard let server = Listening.connected(toPort: port), !state.with({ $0.isCut }) else {
                    shutdown(caller, Int32(SHUT_RDWR))
                    continue
                }

                state.with { $0.held += [caller, server] }
                Self.carry(from: caller, to: server)
                Self.carry(from: server, to: caller)
            }
        }
    }

    func cut() {
        state.with { state in
            state.isCut = true
            state.held.forEach { shutdown($0, Int32(SHUT_RDWR)) }
            state.held = []
        }
    }

    func mend() {
        state.with { $0.isCut = false }
    }

    func end() {
        cut()
        listening.end()
    }

    private static func carry(from: Int32, to: Int32) {
        Thread.detachNewThread {
            var piece = [UInt8](repeating: 0, count: 16384)

            while true {
                let count = recv(from, &piece, piece.count, 0)

                guard count > 0, Listening.say(Array(piece.prefix(count)), to: to) else { break }
            }

            shutdown(to, Int32(SHUT_RDWR))
        }
    }
}
