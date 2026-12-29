@testable import TillerPhone

#if canImport(Glibc)
    import Glibc
#else
    import Darwin
#endif

struct Listening: Sendable {
    let descriptor: Int32
    let port: UInt16

    init() throws {
        let descriptor = socket(AF_INET, Self.stream, 0)
        var place = Self.loopback(port: 0)
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)

        let isListening = withUnsafeMutablePointer(to: &place) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { place in
                bind(descriptor, place, length) == 0 && listen(descriptor, 16) == 0
                    && getsockname(descriptor, place, &length) == 0
            }
        }

        guard isListening else { throw BenchFault.programsUnknown }

        self.descriptor = descriptor
        port = UInt16(bigEndian: place.sin_port)
    }

    func take() -> Int32? {
        let caller = accept(descriptor, nil, nil)

        return caller >= 0 ? caller : nil
    }

    func end() {
        shutdown(descriptor, Int32(SHUT_RDWR))
        close(descriptor)
    }

    static func connected(toPort port: UInt16) -> Int32? {
        let descriptor = socket(AF_INET, stream, 0)
        var place = loopback(port: port)

        let isConnected = withUnsafeMutablePointer(to: &place) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(descriptor, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) == 0
            }
        }

        guard isConnected else {
            close(descriptor)
            return nil
        }

        return descriptor
    }

    static func say(_ bytes: [UInt8], to caller: Int32) -> Bool {
        var sent = 0

        while sent < bytes.count {
            let count = bytes.withUnsafeBytes {
                send(caller, $0.baseAddress?.advanced(by: sent), bytes.count - sent, Int32(MSG_NOSIGNAL))
            }

            guard count > 0 else { return false }

            sent += count
        }

        return true
    }

    private static var stream: Int32 {
        #if canImport(Glibc)
            Int32(SOCK_STREAM.rawValue)
        #else
            SOCK_STREAM
        #endif
    }

    private static func loopback(port: UInt16) -> sockaddr_in {
        var place = sockaddr_in()

        place.sin_family = sa_family_t(AF_INET)
        place.sin_addr.s_addr = inet_addr("127.0.0.1")
        place.sin_port = port.bigEndian

        return place
    }
}
