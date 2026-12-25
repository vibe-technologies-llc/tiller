import Foundation
import TillerMobile

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

struct FileFetch: Sendable {
    private static let patienceForAPiece: TimeInterval = 30
    private static let patienceForAWholeFile: TimeInterval = 60 * 60

    private let load: ViewerLoad
    private let task: URLSessionDataTask?
    private let isWanted = Guarded(true)

    init(load: ViewerLoad, address: String, authority: String?, piecesRead: Guarded<Int>) {
        self.load = load

        guard let url = URL(string: address) else {
            task = nil
            load.wasCut()
            return
        }

        let configuration = URLSessionConfiguration.ephemeral

        configuration.timeoutIntervalForRequest = Self.patienceForAPiece
        configuration.timeoutIntervalForResource = Self.patienceForAWholeFile
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.urlCache = nil

        let reader = PictureReader(authority: authority)
        let session = URLSession(configuration: configuration, delegate: reader, delegateQueue: nil)
        let task = session.dataTask(with: url)

        reader.begin(FileReading(load: load, piecesRead: piecesRead, isWanted: isWanted), task)
        session.finishTasksAndInvalidate()
        self.task = task
    }

    func callOff() {
        isWanted.with { $0 = false }
        load.callOff()
        task?.cancel()
    }
}
