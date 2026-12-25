public struct SavedPrinter: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public var name: String
    public var address: String
    public var likeness: String?
    public var authority: String?

    public init(id: String, name: String, address: String, likeness: String? = nil, authority: String? = nil) {
        self.id = id
        self.name = name
        self.address = address
        self.likeness = likeness
        self.authority = authority
    }
}

public struct Kept: Codable, Equatable, Sendable {
    public var printers: [SavedPrinter] = []
    public var open: String?
    public var look = ""
}
