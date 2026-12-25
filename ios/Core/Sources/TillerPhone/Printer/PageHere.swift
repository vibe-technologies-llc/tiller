import TillerMobile

public enum PageHere: String, CaseIterable, Sendable {
    case dashboard
    case files
    case console
    case cameras

    public static let titles: [(page: PageHere, title: String)] = pages().compactMap { shown in
        PageHere(rawValue: shown.slug).map { ($0, shown.title) }
    }
}
