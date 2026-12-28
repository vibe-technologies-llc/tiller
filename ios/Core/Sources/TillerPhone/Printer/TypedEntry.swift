public struct TypedEntry: Equatable, Sendable {
    public var typed: String?

    public init(typed: String? = nil) {
        self.typed = typed
    }

    public func entered(reported: String) -> String {
        typed ?? reported
    }

    public func shown(reported: String, held: String?) -> String {
        held ?? entered(reported: reported)
    }

    public func typing(_ text: String, shown: String) -> TypedEntry {
        text == shown ? self : TypedEntry(typed: text)
    }

    public func dragged(to held: String?) -> TypedEntry {
        held == nil ? self : TypedEntry()
    }

    public func sent(refused: String?) -> TypedEntry {
        refused == nil ? TypedEntry() : self
    }
}
