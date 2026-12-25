import UIKit
import UniformTypeIdentifiers

enum Clipboard {
    private static let kept: TimeInterval = 120

    static func copyForAMoment(_ secret: String) {
        UIPasteboard.general.setItems(
            [[UTType.plainText.identifier: secret]],
            options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(kept)]
        )
    }
}
