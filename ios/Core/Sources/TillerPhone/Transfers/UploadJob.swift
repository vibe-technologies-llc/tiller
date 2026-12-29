import Foundation
import TillerMobile

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

enum Sent: Sendable {
    case answered(status: UInt16, body: Data)
    case lost
    case unreadable
    case unwritable
    case noRoom
    case calledOff
}

struct UploadSource: Sendable {
    let folder: DownloadFolder
    let path: String
    let freeSpace: @Sendable (URL) -> UInt64?
}

final class UploadJob: Sendable {
    private static let spareRoom: UInt64 = 1024 * 1024
    private static let patienceForAnAnswer: TimeInterval = 300
    private static let patienceForAWholeFile: TimeInterval = 24 * 60 * 60

    private struct State {
        var isCalledOff = false
        var isAnswered = false
        var task: URLSessionDataTask?
    }

    private let haul: PrinterHaul
    private let source: UploadSource
    private let authority: String?
    private let request: @Sendable () -> URLRequest?
    private let moved: @Sendable (UInt64) -> Void
    private let ended: @Sendable (Sent) -> Void
    private let state = Guarded(State())

    init(
        haul: PrinterHaul,
        source: UploadSource,
        authority: String?,
        request: @escaping @Sendable () -> URLRequest?,
        moved: @escaping @Sendable (UInt64) -> Void,
        ended: @escaping @Sendable (Sent) -> Void
    ) {
        self.haul = haul
        self.source = source
        self.authority = authority
        self.request = request
        self.moved = moved
        self.ended = ended
    }

    var isCalledOff: Bool {
        state.with { $0.isCalledOff }
    }

    func begin() {
        DispatchQueue.global(qos: .userInitiated).async { [self] in send() }
    }

    func callOff() -> Bool {
        state.with { state in
            guard !state.isAnswered else { return false }

            state.isCalledOff = true
            state.task?.cancel()

            return true
        }
    }

    func isAnswered() {
        state.with { $0.isAnswered = true }
    }

    private func send() {
        guard let file = source.folder.regularFile(at: source.path) else { return ended(outcome(.unreadable)) }

        let form = UploadForm(fields: haul.fields, name: haul.name)
        let length = form.length(with: file.size)

        if let free = source.freeSpace(source.folder.unfinished), free < length + Self.spareRoom {
            return ended(outcome(.noRoom))
        }

        guard let written = source.folder.startAPartial() else { return ended(outcome(.unwritable)) }

        do throws(FormFault) {
            try form.write(from: file.url, size: file.size, to: written) { isCalledOff }
        } catch {
            try? FileManager.default.removeItem(at: written)

            switch error {
            case .unreadable: return ended(outcome(.unreadable))
            case .unwritable: return ended(outcome(.unwritable))
            case .calledOff: return ended(.calledOff)
            }
        }

        upload(written, as: form, size: file.size)
    }

    private func upload(_ written: URL, as form: UploadForm, size: UInt64) {
        var request = request()

        request?.httpMethod = "POST"
        request?.setValue(form.contentType, forHTTPHeaderField: "Content-Type")

        let isBegun = state.with { state in
            guard !state.isCalledOff, let request else { return false }

            let reader = PictureReader(authority: authority)
            let session = URLSession(configuration: Self.configuration(), delegate: reader, delegateQueue: nil)

            let task = session.uploadTask(with: request, fromFile: written)
            let reading = UploadReading(
                job: self,
                written: written,
                before: UInt64(form.before.count),
                size: size,
                moved: moved,
                ended: ended
            )

            state.task = task
            reader.begin(reading, task)
            session.finishTasksAndInvalidate()

            return true
        }

        if !isBegun {
            try? FileManager.default.removeItem(at: written)
            ended(outcome(.lost))
        }
    }

    private func outcome(_ otherwise: Sent) -> Sent {
        isCalledOff ? .calledOff : otherwise
    }

    private static func configuration() -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral

        configuration.timeoutIntervalForRequest = patienceForAnAnswer
        configuration.timeoutIntervalForResource = patienceForAWholeFile
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.urlCache = nil

        return configuration
    }
}

struct UploadReading: Reading {
    private static let longestAnswer = 64 * 1024
    private static let betweenReports: Duration = .milliseconds(200)

    let isAtThePrinter = true

    private let job: UploadJob
    private let written: URL
    private let before: UInt64
    private let size: UInt64
    private let moved: @Sendable (UInt64) -> Void
    private let ended: @Sendable (Sent) -> Void

    private var status: Int?
    private var body = Data()
    private var lastReport: ContinuousClock.Instant?

    init(
        job: UploadJob,
        written: URL,
        before: UInt64,
        size: UInt64,
        moved: @escaping @Sendable (UInt64) -> Void,
        ended: @escaping @Sendable (Sent) -> Void
    ) {
        self.job = job
        self.written = written
        self.before = before
        self.size = size
        self.moved = moved
        self.ended = ended
    }

    mutating func accepts(status: Int?, expected: Int64) -> Bool {
        self.status = status
        job.isAnswered()

        return true
    }

    mutating func takes(_ piece: Data) -> Bool {
        if body.count < Self.longestAnswer {
            body.append(piece)
        }

        return true
    }

    mutating func sent(_ bytes: Int64) {
        let now = ContinuousClock.now
        let ofTheFile = min(UInt64(max(bytes, 0)) - min(UInt64(max(bytes, 0)), before), size)

        if ofTheFile == size || lastReport.map({ now - $0 >= Self.betweenReports }) ?? true {
            lastReport = now
            moved(ofTheFile)
        }
    }

    func ends(isWhole: Bool) {
        try? FileManager.default.removeItem(at: written)

        if job.isCalledOff {
            ended(.calledOff)
        } else if let status, status >= 200 {
            ended(.answered(status: UInt16(clamping: status), body: body))
        } else {
            ended(.lost)
        }
    }
}
