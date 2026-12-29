import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

enum Carried: Sendable {
    case saved(name: String, bytes: UInt64)
    case refused(status: UInt16, body: Data)
    case lost(bytes: UInt64)
    case unwritable
    case calledOff
}

final class DownloadJob: Sendable {
    private static let patienceForAPiece: TimeInterval = 60
    private static let patienceForAWholeFile: TimeInterval = 24 * 60 * 60

    private struct State {
        var isCalledOff = false
        var isPlaced = false
        var task: URLSessionDataTask?
    }

    let name: String

    private let folder: DownloadFolder
    private let authority: String?
    private let request: @Sendable () -> URLRequest?
    private let moved: @Sendable (UInt64) -> Void
    private let ended: @Sendable (Carried) -> Void
    private let state = Guarded(State())

    init(
        name: String,
        folder: DownloadFolder,
        authority: String?,
        request: @escaping @Sendable () -> URLRequest?,
        moved: @escaping @Sendable (UInt64) -> Void,
        ended: @escaping @Sendable (Carried) -> Void
    ) {
        self.name = name
        self.folder = folder
        self.authority = authority
        self.request = request
        self.moved = moved
        self.ended = ended
    }

    var isCalledOff: Bool {
        state.with { $0.isCalledOff }
    }

    func begin() {
        DispatchQueue.global(qos: .userInitiated).async { [self] in
            fetch(request())
        }
    }

    func callOff() -> Bool {
        state.with { state in
            guard !state.isPlaced else { return false }

            state.isCalledOff = true
            state.task?.cancel()

            return true
        }
    }

    func place(_ partial: URL) throws -> String? {
        try state.with { state in
            guard !state.isCalledOff else { return nil }

            let saved = try folder.place(partial, as: name)

            state.isPlaced = true

            return saved
        }
    }

    private func fetch(_ request: URLRequest?) {
        let isBegun = state.with { state in
            guard !state.isCalledOff, let request else { return false }

            let reader = PictureReader(authority: authority)
            let session = URLSession(configuration: Self.configuration(), delegate: reader, delegateQueue: nil)
            let task = session.dataTask(with: request)

            state.task = task
            reader.begin(DownloadReading(job: self, folder: folder, moved: moved, ended: ended), task)
            session.finishTasksAndInvalidate()

            return true
        }

        if !isBegun {
            ended(isCalledOff ? .calledOff : .lost(bytes: 0))
        }
    }

    private static func configuration() -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral

        configuration.timeoutIntervalForRequest = patienceForAPiece
        configuration.timeoutIntervalForResource = patienceForAWholeFile
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.urlCache = nil

        return configuration
    }
}
