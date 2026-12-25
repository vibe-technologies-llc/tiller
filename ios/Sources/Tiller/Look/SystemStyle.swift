import Observation
import UIKit

@MainActor
@Observable
final class SystemStyle {
    private(set) var isDark = UITraitCollection.current.userInterfaceStyle == .dark

    @ObservationIgnored private var isFollowing = false

    func follow() {
        guard !isFollowing, let scene = UIApplication.shared.connectedScenes.first as? UIWindowScene else { return }

        isFollowing = true
        isDark = scene.traitCollection.userInterfaceStyle == .dark

        scene.registerForTraitChanges([UITraitUserInterfaceStyle.self]) { [weak self] (scene: UIWindowScene, _) in
            self?.isDark = scene.traitCollection.userInterfaceStyle == .dark
        }
    }
}
