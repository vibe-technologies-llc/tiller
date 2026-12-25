import TillerMobile

extension PictureLimits {
    public func fits(width: Int, height: Int) -> Bool {
        let sides = 1...Int(longestSide)

        return sides.contains(width) && sides.contains(height)
    }
}
