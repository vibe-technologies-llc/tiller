import Foundation

protocol Reading: Sendable {
    var isAtThePrinter: Bool { get }

    mutating func accepts(status: Int?, expected: Int64) -> Bool
    mutating func takes(_ piece: Data) -> Bool
    mutating func sent(_ bytes: Int64)
    func ends(isWhole: Bool)
}

extension Reading {
    mutating func sent(_ bytes: Int64) {}
}
