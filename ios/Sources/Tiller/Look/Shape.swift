import SwiftUI

extension Shape where Self == RoundedRectangle {
    static var card: RoundedRectangle { RoundedRectangle(cornerRadius: 20, style: .continuous) }
    static var sheet: RoundedRectangle { RoundedRectangle(cornerRadius: 28, style: .continuous) }
    static var inside: RoundedRectangle { RoundedRectangle(cornerRadius: 12, style: .continuous) }
    static var swatch: RoundedRectangle { RoundedRectangle(cornerRadius: 6, style: .continuous) }
}
