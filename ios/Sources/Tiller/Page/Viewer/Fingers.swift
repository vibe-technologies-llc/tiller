import SwiftUI
import TillerPhone
import UIKit

struct Fingers: UIViewRepresentable {
    let viewing: Viewing
    let density: Double

    func makeUIView(context: Context) -> TouchedArea {
        TouchedArea(viewing: viewing)
    }

    func updateUIView(_ area: TouchedArea, context: Context) {
        area.density = density
    }
}

final class TouchedArea: UIView {
    var density = 1.0

    private let viewing: Viewing
    private var fingers: [ObjectIdentifier: Int32] = [:]
    private var nextFinger: Int32 = 0

    init(viewing: Viewing) {
        self.viewing = viewing
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        backgroundColor = .clear
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        nil
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            let finger = nextFinger
            let at = pixels(of: touch)

            nextFinger &+= 1
            fingers[ObjectIdentifier(touch)] = finger
            viewing.take(finger: finger, x: at.x, y: at.y)
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        for touch in touches {
            guard let finger = fingers[ObjectIdentifier(touch)] else { continue }

            let at = pixels(of: touch)

            viewing.move(finger: finger, x: at.x, y: at.y)
        }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        letGo(of: touches.map(ObjectIdentifier.init))
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        letGo(of: touches.map(ObjectIdentifier.init))
    }

    override func willMove(toWindow window: UIWindow?) {
        super.willMove(toWindow: window)

        if window == nil {
            letGo(of: Array(fingers.keys))
        }
    }

    private func letGo(of touches: [ObjectIdentifier]) {
        for touch in touches {
            if let finger = fingers.removeValue(forKey: touch) {
                viewing.letGo(finger: finger)
            }
        }
    }

    private func pixels(of touch: UITouch) -> (x: Double, y: Double) {
        let at = touch.location(in: self)

        return (Double(at.x) * density, Double(at.y) * density)
    }
}
