import Foundation

struct PictureReading: Reading {
    private let limit: Int
    private let file: FileHandle?
    private let answered: CheckedContinuation<Data?, Never>
    private var data = Data()
    private var length = 0
    private var isGivenUp = false

    let isAtThePrinter: Bool

    init(limit: Int, isAtThePrinter: Bool, into file: FileHandle?, answered: CheckedContinuation<Data?, Never>) {
        self.limit = limit
        self.isAtThePrinter = isAtThePrinter
        self.file = file
        self.answered = answered
    }

    mutating func accepts(status: Int?, expected: Int64) -> Bool {
        isGivenUp = status != 200 || expected > Int64(limit)

        return !isGivenUp
    }

    mutating func takes(_ piece: Data) -> Bool {
        length += piece.count
        isGivenUp = isGivenUp || length > limit

        if !isGivenUp {
            keep(piece)
        }

        return !isGivenUp
    }

    private mutating func keep(_ piece: Data) {
        guard let file else {
            data.append(piece)
            return
        }

        do {
            try file.write(contentsOf: piece)
        } catch {
            isGivenUp = true
        }
    }

    func ends(isWhole: Bool) {
        answered.resume(returning: isWhole && !isGivenUp ? data : nil)
    }
}
