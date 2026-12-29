import Foundation

struct DownloadReading: Reading {
    private static let longestRefusal = 64 * 1024
    private static let betweenReports: Duration = .milliseconds(200)

    let isAtThePrinter = true

    private let job: DownloadJob
    private let folder: DownloadFolder
    private let moved: @Sendable (UInt64) -> Void
    private let ended: @Sendable (Carried) -> Void

    private var status: Int?
    private var expected: Int64 = -1
    private var received: UInt64 = 0
    private var refusal = Data()
    private var partial: URL?
    private var file: FileHandle?
    private var isUnwritable = false
    private var lastReport: ContinuousClock.Instant?

    init(
        job: DownloadJob,
        folder: DownloadFolder,
        moved: @escaping @Sendable (UInt64) -> Void,
        ended: @escaping @Sendable (Carried) -> Void
    ) {
        self.job = job
        self.folder = folder
        self.moved = moved
        self.ended = ended
    }

    mutating func accepts(status: Int?, expected: Int64) -> Bool {
        self.status = status
        self.expected = expected

        if status == 200 {
            partial = folder.startAPartial()
            file = partial.flatMap { try? FileHandle(forWritingTo: $0) }
            isUnwritable = file == nil
        }

        return !isUnwritable
    }

    mutating func takes(_ piece: Data) -> Bool {
        guard let file else {
            if refusal.count < Self.longestRefusal {
                refusal.append(piece)
            }

            return true
        }

        do {
            try file.write(contentsOf: piece)
        } catch {
            isUnwritable = true
            return false
        }

        received += UInt64(piece.count)
        report()

        return true
    }

    func ends(isWhole: Bool) {
        let isClosed = (try? file?.close()) != nil || file == nil
        let outcome = outcome(isWhole: isWhole, isClosed: isClosed)

        if let partial {
            try? FileManager.default.removeItem(at: partial)
        }

        ended(outcome)
    }

    private func outcome(isWhole: Bool, isClosed: Bool) -> Carried {
        if job.isCalledOff {
            return .calledOff
        }

        if isUnwritable || !isClosed {
            return .unwritable
        }

        if let status, status != 200, (400...599).contains(status) {
            return .refused(status: UInt16(clamping: status), body: refusal)
        }

        guard isWhole, status == 200, let partial, Int64(clamping: received) >= expected else {
            return .lost(bytes: received)
        }

        do {
            guard let saved = try job.place(partial) else { return .calledOff }

            return .saved(name: saved, bytes: received)
        } catch {
            return .unwritable
        }
    }

    private mutating func report() {
        let now = ContinuousClock.now

        if lastReport.map({ now - $0 >= Self.betweenReports }) ?? true {
            lastReport = now
            moved(received)
        }
    }
}
