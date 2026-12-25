import Foundation
import TillerMobile

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

struct FileFetch: Sendable {
    private static let patienceForAPiece: TimeInterval = 30
    private static let patienceForAWholeFile: TimeInterval = 60 * 60

    private let load: ViewerLoad
    private let task = Guarded<URLSessionDataTask?>(nil)
    private let isWanted = Guarded(true)

    init(load: ViewerLoad, address: @escaping @Sendable () -> String?, authority: String?, piecesRead: Guarded<Int>) {
        self.load = load

        DispatchQueue.global(qos: .userInitiated).async { [self] in
            begin(address().flatMap { URL(string: $0) }, authority, piecesRead)
        }
    }

    func callOff() {
        isWanted.with { $0 = false }
        load.callOff()
        task.with { $0?.cancel() }
    }

    private func begin(_ url: URL?, _ authority: String?, _ piecesRead: Guarded<Int>) {
        task.with { task in
            guard isWanted.with({ $0 }) else { return }

            guard let url else {
                load.wasCut()
                return
            }

            let reader = PictureReader(authority: authority)
            let session = URLSession(configuration: Self.configuration(), delegate: reader, delegateQueue: nil)
            let fetching = session.dataTask(with: url)

            task = fetching
            reader.begin(FileReading(load: load, piecesRead: piecesRead, isWanted: isWanted), fetching)
            session.finishTasksAndInvalidate()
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
