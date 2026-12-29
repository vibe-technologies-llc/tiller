import Foundation

@testable import TillerPhone

#if canImport(Glibc)
    import Glibc
#else
    import Darwin
#endif

final class SmallServer: Sendable {
    let address: String
    let heard = Guarded(false)

    private let listening: Int32
    private let held = Guarded<[Int32]>([])

    init(saying reply: Data, thenHangsUp: Bool) throws {
        #if canImport(Glibc)
            let stream = Int32(SOCK_STREAM.rawValue)
        #else
            let stream = SOCK_STREAM
        #endif

        let listening = socket(AF_INET, stream, 0)
        var place = sockaddr_in()
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)

        place.sin_family = sa_family_t(AF_INET)
        place.sin_addr.s_addr = inet_addr("127.0.0.1")

        let isListening = withUnsafeMutablePointer(to: &place) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { place in
                bind(listening, place, length) == 0 && listen(listening, 4) == 0
                    && getsockname(listening, place, &length) == 0
            }
        }

        guard isListening else { throw BenchFault.programsUnknown }

        self.listening = listening
        address = "http://127.0.0.1:\(UInt16(bigEndian: place.sin_port))/file"

        Thread.detachNewThread { [heard, held] in
            while true {
                let caller = accept(listening, nil, nil)

                guard caller >= 0 else { return }

                var request = [UInt8](repeating: 0, count: 4096)
                _ = recv(caller, &request, request.count, 0)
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

    func end() {
        held.with { callers in
            callers.forEach { close($0) }
            callers = []
        }
        shutdown(listening, Int32(SHUT_RDWR))
        close(listening)
    }
}
