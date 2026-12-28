import TillerMobile

public enum PageHere: String, CaseIterable, Sendable {
    case dashboard
    case files
    case queue
    case history
    case bedMesh = "bed-mesh"
    case viewer
    case console
    case cameras
    case timelapse
    case lights
    case machine
    case settings

    public static let titles: [(page: PageHere, title: String)] = pages().compactMap { shown in
        PageHere(rawValue: shown.slug).map { ($0, shown.title) }
    }

    public static let inTheBar = titles.filter(\.page.isInTheBar)
    public static let beyondTheBar = titles.filter { !$0.page.isInTheBar }

    public var isInTheBar: Bool {
        switch self {
        case .dashboard, .files, .console, .cameras: true
        default: false
        }
    }

    public var title: String {
        Self.titles.first { $0.page == self }?.title ?? rawValue
    }
}
