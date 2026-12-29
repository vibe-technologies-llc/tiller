import Foundation

@testable import TillerPhone

#if canImport(Glibc)
    import Glibc
#else
    import Darwin
#endif

final class SmallServer: Sendable {
    enum Enough: Sendable {
        case anything
        case bytes(Int)
        case endingWith(String)

        func isHeard(_ count: Int, ending: [UInt8]) -> Bool {
            switch self {
            case .anything: true
            case .bytes(let wanted): count >= wanted
            case .endingWith(let text): ending.suffix(text.utf8.count).elementsEqual(text.utf8)
            }
        }
    }

    let address: String
    let heard = Guarded(false)
    let firstHeard = Guarded("")

    private let listening: Listening
    private let held = Guarded<[Int32]>([])

    init(saying reply: Data, thenHangsUp: Bool, afterHearing enough: Enough = .anything) throws {
        let listening = try Listening()

        self.listening = listening
        address = "http://127.0.0.1:\(listening.port)/file"

        Thread.detachNewThread { [heard, firstHeard, held] in
            while let caller = listening.take() {
                Self.hear(caller, until: enough, firstHeard: firstHeard)
                _ = reply.withUnsafeBytes { send(caller, $0.baseAddress, $0.count, 0) }

                heard.with { $0 = true }

                if thenHangsUp {
                    close(caller)
                } else {
                    held.with { $0.append(caller) }
                }
            }
        }
    }

    private static func hear(_ caller: Int32, until enough: Enough, firstHeard: Guarded<String>) {
        var piece = [UInt8](repeating: 0, count: 4096)
        var ending: [UInt8] = []
        var total = 0

        repeat {
            let count = recv(caller, &piece, piece.count, 0)

            guard count > 0 else { return }

            if total == 0 {
                firstHeard.with { $0 = String(decoding: piece.prefix(count), as: UTF8.self) }
            }

            total += count
            ending = Array((ending + piece.prefix(count)).suffix(128))
        } while !enough.isHeard(total, ending: ending)
    }

    func end() {
        held.with { callers in
            callers.forEach { close($0) }
            callers = []
        }
        listening.end()
    }
}
