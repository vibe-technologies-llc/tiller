import Foundation

final class Hand: @unchecked Sendable {
    typealias Work = @Sendable () -> Void

    private static let roomForTheBoundary = 2 * 1024 * 1024

    private let condition = NSCondition()
    private var waiting: [Work] = []
    private var isFinished = false

    init(_ name: String, isUrgent: Bool = false) {
        let thread = Thread { [self] in
            Thread.current.name = name
            workUntilFinished()
        }

        thread.stackSize = Self.roomForTheBoundary
        thread.qualityOfService = isUrgent ? .userInteractive : .userInitiated
        thread.start()
    }

    @discardableResult
    func run(_ work: @escaping Work) -> Bool {
        condition.lock()
        defer { condition.unlock() }

        if !isFinished {
            waiting.append(work)
            condition.signal()
        }

        return !isFinished
    }

    func waitForWhatWasAsked() {
        let isDone = DispatchSemaphore(value: 0)

        if run({ isDone.signal() }) {
            isDone.wait()
        }
    }

    func finish() {
        condition.lock()
        defer { condition.unlock() }

        isFinished = true
        condition.signal()
    }

    private func workUntilFinished() {
        while let work = next() {
            #if canImport(ObjectiveC)
                autoreleasepool(invoking: work)
            #else
                work()
            #endif
        }
    }

    private func next() -> Work? {
        condition.lock()
        defer { condition.unlock() }

        while waiting.isEmpty && !isFinished {
            condition.wait()
        }

        return waiting.isEmpty ? nil : waiting.removeFirst()
    }
}
