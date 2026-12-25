import TillerMobile

public struct PictureWish: Equatable, Sendable {
    private static let longestSide = 4096.0
    private static let mostPixels = 4096.0 * 2048.0
    private static let highestDensity = 10.0

    public let area: PrinterPictureArea
    public let colours: PrinterViewerColours

    public init?(width: Double, height: Double, scale: Double, colours: PrinterViewerColours) {
        let pixels = (width: width * scale, height: height * scale)

        guard pixels.width >= 1, pixels.height >= 1, pixels.width.isFinite, pixels.height.isFinite, scale > 0 else {
            return nil
        }

        let fit = min(
            1,
            Self.longestSide / max(pixels.width, pixels.height),
            (Self.mostPixels / (pixels.width * pixels.height)).squareRoot()
        )

        area = PrinterPictureArea(
            widthPixels: UInt32(max(pixels.width * fit, 1)),
            heightPixels: UInt32(max(pixels.height * fit, 1)),
            density: min(scale * fit, Self.highestDensity)
        )
        self.colours = colours
    }
}
