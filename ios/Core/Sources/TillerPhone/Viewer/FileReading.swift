import Foundation
import TillerMobile

struct FileReading: Reading {
    private static let longestRefusal = 64 * 1024

    let load: ViewerLoad
    let piecesRead: Guarded<Int>
    let isWanted: Guarded<Bool>
    let isAtThePrinter = true

    private var status: Int?
    private var expected: Int64 = -1
    private var received: Int64 = 0
    private var refusal = Data()

    init(load: ViewerLoad, piecesRead: Guarded<Int>, isWanted: Guarded<Bool>) {
        self.load = load
        self.piecesRead = piecesRead
        self.isWanted = isWanted
    }

    mutating func accepts(status: Int?, expected: Int64) -> Bool {
        self.status = status
        self.expected = expected

        return true
    }

    mutating func takes(_ piece: Data) -> Bool {
        guard isWanted.with({ $0 }) else { return false }

        if status == 200 {
            received += Int64(piece.count)
            load.read(piece: piece)
            piecesRead.with { $0 += 1 }
        } else if refusal.count < Self.longestRefusal {
            refusal.append(piece)
        }

        return true
    }

    func ends(isWhole: Bool) {
        if let status, status != 200 {
            load.wasRefused(status: UInt16(clamping: status), body: refusal)
        } else if isWhole && status == 200 && received >= expected {
            load.hasReadAll()
        } else {
            load.wasCut()
        }
    }
}
