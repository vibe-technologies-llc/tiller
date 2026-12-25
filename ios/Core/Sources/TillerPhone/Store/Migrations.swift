struct Migrations: Sendable {
    typealias Fields = [String: Any]
    typealias Step = @Sendable (Fields) throws -> Fields

    static let version = "version"
    static let all = Migrations(steps: [])

    let steps: [Step]

    var newest: Int {
        steps.count + 1
    }

    func bringUpToDate(_ kept: Fields) throws -> Fields {
        guard let found = kept[Self.version] as? Int else { throw StoreFault.versionMissing }
        guard (1...newest).contains(found) else { throw StoreFault.unknownVersion(found: found, newest: newest) }

        return try steps.dropFirst(found - 1).reduce(kept) { older, step in try step(older) }
    }
}
