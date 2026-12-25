import Foundation

public struct TypedFields: Equatable, RawRepresentable, Sendable {
    public var fields: [String: String] = [:]

    public init() {}

    public init?(rawValue: String) {
        guard let fields = try? JSONDecoder().decode([String: String].self, from: Data(rawValue.utf8)) else { return nil }

        self.fields = fields
    }

    public mutating func keep(_ text: String, as key: String, isSecret: Bool) {
        if !isSecret {
            fields[key] = text
        }
    }

    public var rawValue: String {
        let encoder = JSONEncoder()

        encoder.outputFormatting = .sortedKeys

        return (try? encoder.encode(fields)).map { String(decoding: $0, as: UTF8.self) } ?? "{}"
    }
}
