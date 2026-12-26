import Foundation
import Observation
import TillerMobile

@MainActor
@Observable
public final class LogSource {
    private static let failure = "The log could not be fetched from the printer."

    public private(set) var isOpening = false
    public private(set) var file: URL?
    public private(set) var trouble: String?
    public private(set) var name: String?

    private let pictures: PictureSource
    private var task: Task<Void, Never>?

    init(pictures: PictureSource) {
        self.pictures = pictures
    }

    public func open(_ log: ShownLog) {
        task?.cancel()
        removeFile()
        isOpening = true
        trouble = nil
        name = log.name

        let pictures = pictures
        task = Task { [weak self] in
            let file = FileManager.default.temporaryDirectory
                .appendingPathComponent("tiller-log-\(UUID().uuidString)")
                .appendingPathExtension("log")
            let place = ShownAddress(address: log.fetch, isAtThePrinter: true)
            let fetched = await pictures.keep(place, in: file, atMost: Int.max)

            guard !Task.isCancelled else {
                try? FileManager.default.removeItem(at: file)
                return
            }

            guard let self else {
                try? FileManager.default.removeItem(at: file)
                return
            }

            isOpening = false

            if fetched {
                self.file = file
            } else {
                try? FileManager.default.removeItem(at: file)
                trouble = Self.failure
            }
        }
    }

    public func close() {
        task?.cancel()
        task = nil
        isOpening = false
        name = nil
        removeFile()
    }

    private func removeFile() {
        if let file {
            try? FileManager.default.removeItem(at: file)
            self.file = nil
        }
    }
}
