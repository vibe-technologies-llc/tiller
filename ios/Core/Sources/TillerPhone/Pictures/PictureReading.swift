import Foundation

struct PictureReading: Reading {
    private let limit: Int
    private let answered: CheckedContinuation<Data?, Never>
    private var data = Data()
    private var isGivenUp = false

    let isAtThePrinter: Bool

    init(limit: Int, isAtThePrinter: Bool, answered: CheckedContinuation<Data?, Never>) {
        self.limit = limit
        self.isAtThePrinter = isAtThePrinter
        self.answered = answered
    }

    mutating func accepts(status: Int?, expected: Int64) -> Bool {
        isGivenUp = status != 200 || expected > Int64(limit)

        return !isGivenUp
    }

    mutating func takes(_ piece: Data) -> Bool {
        isGivenUp = isGivenUp || data.count + piece.count > limit

        if !isGivenUp {
            data.append(piece)
        }

        return !isGivenUp
    }

    func ends(isWhole: Bool) {
        answered.resume(returning: isWhole && !isGivenUp ? data : nil)
    }
}
