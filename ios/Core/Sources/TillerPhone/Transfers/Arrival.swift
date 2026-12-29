import Foundation

public struct Arrived: Equatable, Sendable {
    static let unreadable = "tiller could not read a file that was opened with it."
    static let noRoom = "The phone has no room for a file that was opened with tiller."

    public var paths: [String] = []
    public var trouble: String?
}

func reachingInto<Value>(_ url: URL, _ read: (URL) throws -> Value) throws -> Value {
    #if canImport(Darwin)
        let isScoped = url.startAccessingSecurityScopedResource()

        defer {
            if isScoped {
                url.stopAccessingSecurityScopedResource()
            }
        }

        var outcome: Result<Value, any Error>?
        var refusal: NSError?

        NSFileCoordinator().coordinate(readingItemAt: url, options: [], error: &refusal) { readable in
            outcome = Result { try read(readable) }
        }

        guard let outcome else { throw refusal ?? ArrivalFault.notAFile }

        return try outcome.get()
    #else
        return try read(url)
    #endif
}
