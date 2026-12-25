import Foundation
import TillerMobile

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

public final class PictureSource: Sendable {
    private static let patience: TimeInterval = 12
    private static let patienceForAWholePicture: TimeInterval = 30
    private static let patienceForAWholeFilm: TimeInterval = 600
    public static let largestFilm = 512 * 1024 * 1024

    private let reader: PictureReader
    private let session: URLSession
    private let filmReader: PictureReader
    private let films: URLSession
    private let isOpen = Guarded(true)
    private let addressOf: @Sendable (ShownAddress) -> String
    private let fetchAddressOf: @Sendable (ShownAddress) -> String?

    public let limits: PictureLimits

    init(
        authority: String?,
        limits: PictureLimits = pictureLimits(),
        addressOf: @escaping @Sendable (ShownAddress) -> String,
        addressOfPrinter: (@Sendable (ShownAddress) -> String?)? = nil
    ) {
        let configuration = URLSessionConfiguration.ephemeral

        configuration.timeoutIntervalForRequest = Self.patience
        configuration.timeoutIntervalForResource = Self.patienceForAWholePicture
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.urlCache = nil

        self.limits = limits
        self.addressOf = addressOf
        fetchAddressOf = addressOfPrinter ?? addressOf
        reader = PictureReader(authority: authority)
        session = URLSession(configuration: configuration, delegate: reader, delegateQueue: nil)
        configuration.timeoutIntervalForResource = Self.patienceForAWholeFilm
        filmReader = PictureReader(authority: authority)
        films = URLSession(configuration: configuration, delegate: filmReader, delegateQueue: nil)
    }

    deinit {
        close()
    }

    public func address(of place: ShownAddress) -> String {
        addressOf(place)
    }

    func addressToFetch(_ place: ShownAddress) -> String? {
        fetchAddressOf(place)
    }

    private func addressOnceKnown(_ place: ShownAddress) async -> String? {
        await withCheckedContinuation { known in
            DispatchQueue.global(qos: .userInitiated).async { [fetchAddressOf] in
                known.resume(returning: fetchAddressOf(place))
            }
        }
    }

    public func bytes(of place: ShownAddress) async -> Data? {
        await read(place, by: reader, of: session, atMost: Int(limits.bytes), into: nil)
    }

    public func keep(_ place: ShownAddress, in file: URL, atMost limit: Int = PictureSource.largestFilm) async -> Bool {
        guard FileManager.default.createFile(atPath: file.path, contents: nil),
            let handle = try? FileHandle(forWritingTo: file)
        else { return false }

        let isWhole = await read(place, by: filmReader, of: films, atMost: limit, into: handle) != nil

        try? handle.close()

        if !isWhole {
            try? FileManager.default.removeItem(at: file)
        }

        return isWhole
    }

    private func read(
        _ place: ShownAddress,
        by reader: PictureReader,
        of session: URLSession,
        atMost limit: Int,
        into file: FileHandle?
    ) async -> Data? {
        guard let address = await addressOnceKnown(place), let url = URL(string: address) else { return nil }

        let task = isOpen.with { isOpen in isOpen ? session.dataTask(with: url) : nil }

        guard let task else { return nil }

        return await withTaskCancellationHandler {
            await withCheckedContinuation { answered in
                let reading = PictureReading(
                    limit: limit,
                    isAtThePrinter: place.isAtThePrinter,
                    into: file,
                    answered: answered
                )

                isOpen.with { isOpen in
                    if isOpen {
                        reader.begin(reading, task)
                    } else {
                        reading.ends(isWhole: false)
                    }
                }
            }
        } onCancel: {
            task.cancel()
        }
    }

    func close() {
        isOpen.with { isOpen in
            isOpen = false
            session.invalidateAndCancel()
            films.invalidateAndCancel()
        }
    }
}
