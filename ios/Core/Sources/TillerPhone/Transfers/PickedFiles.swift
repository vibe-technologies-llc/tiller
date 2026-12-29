import Foundation

public struct PickedFiles: Equatable, RawRepresentable, Sendable {
    public private(set) var paths: [String]

    public init(_ paths: [String] = []) {
        self.paths = paths
    }

    public init?(rawValue: String) {
        guard let paths = try? JSONDecoder().decode([String].self, from: Data(rawValue.utf8)) else { return nil }

        self.paths = paths
    }

    public var rawValue: String {
        (try? JSONEncoder().encode(paths)).map { String(decoding: $0, as: UTF8.self) } ?? "[]"
    }

    public func contains(_ path: String) -> Bool {
        paths.contains(path)
    }

    public mutating func toggle(_ path: String) {
        if contains(path) {
            paths.removeAll { $0 == path }
        } else {
            paths.append(path)
        }
    }
}
