import Foundation
import TillerMobile

#if canImport(CoreGraphics)
    import CoreGraphics
#endif

public struct ViewerFrame: Sendable {
    private static let bytesOfAPixel = 4

    public let width: Int
    public let height: Int
    public let isWhole: Bool
    public let pixels: Data

    #if canImport(CoreGraphics)
        public let image: CGImage
    #endif

    init?(_ picture: ShownViewerPicture) {
        let width = Int(picture.width)
        let height = Int(picture.height)

        guard width > 0, height > 0, picture.pixels.count == width * height * Self.bytesOfAPixel else { return nil }

        self.width = width
        self.height = height
        isWhole = picture.isWhole
        pixels = picture.pixels

        #if canImport(CoreGraphics)
            guard
                let provider = CGDataProvider(data: picture.pixels as CFData),
                let space = CGColorSpace(name: CGColorSpace.sRGB),
                let image = CGImage(
                    width: width,
                    height: height,
                    bitsPerComponent: 8,
                    bitsPerPixel: 8 * Self.bytesOfAPixel,
                    bytesPerRow: width * Self.bytesOfAPixel,
                    space: space,
                    bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                    provider: provider,
                    decode: nil,
                    shouldInterpolate: true,
                    intent: .defaultIntent
                )
            else { return nil }

            self.image = image
        #endif
    }
}
