final class LetGoOn<Held: AnyObject & Sendable>: Sendable {
    private let owned: Unmanaged<Held>
    private let hand: Hand

    init(_ hand: Hand, _ held: Held) {
        self.hand = hand
        owned = .passRetained(held)
    }

    var held: Held {
        owned.takeUnretainedValue()
    }

    deinit {
        let owned = owned

        hand.run { owned.release() }
    }
}
