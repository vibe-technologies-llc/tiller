import UIKit

@MainActor
final class TimeInTheBack {
    private var asked = UIBackgroundTaskIdentifier.invalid

    init() {
        asked = UIApplication.shared.beginBackgroundTask(withName: "Closing the connection") { [self] in
            isNoLongerNeeded()
        }
    }

    func isNoLongerNeeded() {
        if asked != .invalid {
            UIApplication.shared.endBackgroundTask(asked)
            asked = .invalid
        }
    }
}
