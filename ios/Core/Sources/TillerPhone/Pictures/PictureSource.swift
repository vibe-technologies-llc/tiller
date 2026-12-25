import Foundation
import TillerMobile

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

public final class PictureSource: Sendable {
    private static let patience: TimeInterval = 12
    private static let patienceForAWholePicture: TimeInterval = 30

    private let reader: PictureReader
    private let session: URLSession
    private let isOpen = Guarded(true)
    private let addressOf: @Sendable (ShownAddress) -> String

    public let limits: PictureLimits

    init(
        authority: String?,
        limits: PictureLimits = pictureLimits(),
        addressOf: @escaping @Sendable (ShownAddress) -> String
    ) {
        let configuration = URLSessionConfiguration.ephemeral

        configuration.timeoutIntervalForRequest = Self.patience
        configuration.timeoutIntervalForResource = Self.patienceForAWholePicture
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.urlCache = nil

        self.limits = limits
        self.addressOf = addressOf
        reader = PictureReader(authority: authority)
        session = URLSession(configuration: configuration, delegate: reader, delegateQueue: nil)
    }

    deinit {
        close()
    }

    public func address(of place: ShownAddress) -> String {
        addressOf(place)
    }

    public func bytes(of place: ShownAddress) async -> Data? {
        guard let url = URL(string: addressOf(place)) else { return nil }

        return await withCheckedContinuation { answered in
            let reading = PictureReading(
                limit: Int(limits.bytes),
                isAtThePrinter: place.isAtThePrinter,
                answered: answered
            )

            isOpen.with { isOpen in
                if isOpen {
                    reader.begin(reading, session.dataTask(with: url))
                } else {
                    reading.ends(isWhole: false)
                }
            }
        }
    }

    func close() {
        isOpen.with { isOpen in
            isOpen = false
            session.invalidateAndCancel()
        }
    }
}
