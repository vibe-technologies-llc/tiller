import TillerMobile

public struct CameraSight: Equatable, Sendable {
    public var isInSight: Bool
    public var isInFront: Bool
    public var isOn: Bool
    public var largestSide: Int
    public var still: ShownStill?

    public init(isInSight: Bool, isInFront: Bool, isOn: Bool, largestSide: Int, still: ShownStill?) {
        self.isInSight = isInSight
        self.isInFront = isInFront
        self.isOn = isOn
        self.largestSide = largestSide
        self.still = still
    }

    public var isWatched: Bool {
        isInSight && isInFront && isOn && largestSide > 0
    }

    static let away = CameraSight(isInSight: false, isInFront: false, isOn: false, largestSide: 0, still: nil)
}

public struct CameraWords: Equatable, Sendable {
    public let words: String
    public let link: String?
}
