import SwiftUI

extension Font {
    static let pageTitle = custom("Inter-SemiBold", size: 28, relativeTo: .title)
    static let heading = custom("Inter-SemiBold", size: 17, relativeTo: .headline)
    static let words = custom("Inter-Regular", size: 16, relativeTo: .body)
    static let strongWords = custom("Inter-SemiBold", size: 16, relativeTo: .body)
    static let quiet = custom("Inter-Regular", size: 14, relativeTo: .subheadline)
    static let label = custom("Inter-Regular", size: 13, relativeTo: .caption)
    static let figures = words.monospacedDigit()
    static let strongFigures = strongWords.monospacedDigit()
    static let smallFigures = label.monospacedDigit()
    static let marks = custom("Inter-Regular", fixedSize: 10).monospacedDigit()
    static let share = custom("Inter-SemiBold", size: 34, relativeTo: .largeTitle).monospacedDigit()
    static let code = custom("JetBrainsMono-Regular", size: 15, relativeTo: .body)
    static let smallCode = custom("JetBrainsMono-Regular", size: 12, relativeTo: .caption)
}
