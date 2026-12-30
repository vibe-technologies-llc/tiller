public enum TabHere: Hashable, Sendable {
    case page(PageHere)
    case more
}

public struct PlaceHere: Equatable, Sendable {
    public private(set) var page = PageHere.dashboard
    public private(set) var isAtMore = false
    private var before: PageHere?

    public init() {}

    public var tab: TabHere {
        isAtMore || !page.isInTheBar ? .more : .page(page)
    }

    public var openPage: PageHere? {
        isAtMore ? nil : page
    }

    public var titleOfTheWayBack: String {
        before?.title ?? "More"
    }

    public mutating func choose(_ tab: TabHere) {
        before = nil

        switch tab {
        case .page(let page):
            self.page = page
            isAtMore = false
        case .more:
            isAtMore = true
        }
    }

    public mutating func open(_ next: PageHere) {
        guard next != openPage else { return }

        before = openPage
        page = next
        isAtMore = false
    }

    public mutating func goBack() {
        if let before {
            page = before
            self.before = nil
        } else {
            isAtMore = true
        }
    }
}

extension PlaceHere: RawRepresentable {
    private static let more = "more"

    public init?(rawValue: String) {
        let parts = rawValue.split(separator: ",", omittingEmptySubsequences: false).map(String.init)

        guard parts.count == 3, let page = PageHere(rawValue: parts[0]) else { return nil }

        self.page = page
        isAtMore = parts[1] == Self.more
        before = PageHere(rawValue: parts[2])
    }

    public var rawValue: String {
        [page.rawValue, isAtMore ? Self.more : "", before?.rawValue ?? ""].joined(separator: ",")
    }
}
