import Foundation

protocol Reading: Sendable {
    var isAtThePrinter: Bool { get }

    mutating func accepts(status: Int?, expected: Int64) -> Bool
    mutating func takes(_ piece: Data) -> Bool
    func ends(isWhole: Bool)
}
