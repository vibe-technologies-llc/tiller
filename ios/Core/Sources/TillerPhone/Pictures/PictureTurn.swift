import TillerMobile

public enum PictureTurn: Sendable {
    case upright
    case mirrored
    case upsideDown
    case upsideDownMirrored
    case leftMirrored
    case right
    case rightMirrored
    case left

    public init(clockwiseDegrees: UInt16, isMirroredAcross: Bool, isMirroredDown: Bool) {
        let quarters = (Int(clockwiseDegrees) / 90 + (isMirroredDown ? 2 : 0)) % 4
        let isMirrored = isMirroredAcross != isMirroredDown

        self =
            switch quarters {
            case 0: isMirrored ? .mirrored : .upright
            case 1: isMirrored ? .leftMirrored : .right
            case 2: isMirrored ? .upsideDownMirrored : .upsideDown
            default: isMirrored ? .rightMirrored : .left
            }
    }

    public var liesOnItsSide: Bool {
        switch self {
        case .left, .right, .leftMirrored, .rightMirrored: true
        case .upright, .mirrored, .upsideDown, .upsideDownMirrored: false
        }
    }
}

extension ShownCameraCard {
    public var turn: PictureTurn {
        PictureTurn(
            clockwiseDegrees: rotationDegrees,
            isMirroredAcross: isMirroredAcross,
            isMirroredDown: isMirroredDown
        )
    }

    public var widthToHeight: Double {
        let shape = width > 0 && height > 0 ? Double(width) / Double(height) : 4 / 3

        return turn.liesOnItsSide ? 1 / shape : shape
    }
}
