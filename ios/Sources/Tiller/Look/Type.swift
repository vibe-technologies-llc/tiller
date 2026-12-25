import SwiftUI

extension Font {
    static let pageTitle = custom("Inter-SemiBold", size: 22, relativeTo: .title2)
    static let heading = custom("Inter-SemiBold", size: 16, relativeTo: .headline)
    static let words = custom("Inter-Regular", size: 16, relativeTo: .body)
    static let quiet = custom("Inter-Regular", size: 14, relativeTo: .subheadline)
    static let label = custom("Inter-Regular", size: 12, relativeTo: .caption)
    static let figures = custom("JetBrainsMono-Regular", size: 15, relativeTo: .body)
    static let smallFigures = custom("JetBrainsMono-Regular", size: 12, relativeTo: .caption)
    static let marks = custom("JetBrainsMono-Regular", fixedSize: 10)
    static let share = custom("JetBrainsMono-Bold", size: 24, relativeTo: .title)
}
