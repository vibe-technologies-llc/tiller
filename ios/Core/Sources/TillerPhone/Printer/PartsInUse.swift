import TillerMobile

public enum PartsFocus: Hashable, Sendable {
    case summary
    case part(String)
}

public struct PartsInUse: Sendable {
    private var offered: Set<String> = []
    private var pressed: String?
    private var focused: String?

    public init() {}

    public mutating func press(_ part: String) {
        pressed = part
    }

    public mutating func decline() {
        pressed = nil
    }

    public mutating func focus(_ place: PartsFocus?, among rows: [ShownPart]) {
        switch place {
        case .part(let name): focused = name
        case .summary: focused = nil

        case nil:
            if let focused, Self.offered(by: rows).contains(focused) {
                self.focused = nil
            }
        }
    }

    public mutating func isSummaryDue(after rows: [ShownPart]) -> Bool {
        let now = Self.offered(by: rows)
        let gone = offered.subtracting(now).filter { name in rows.contains { $0.name == name && $0.isLeftOut } }
        let isDue = gone.contains { $0 == pressed || $0 == focused }

        offered = now
        pressed = pressed.flatMap { now.contains($0) ? $0 : nil }
        focused = focused.flatMap { now.contains($0) ? $0 : nil }

        return isDue
    }

    public static func offered(by rows: [ShownPart]) -> Set<String> {
        Set(rows.filter { !$0.isLeftOut }.map(\.name))
    }
}
