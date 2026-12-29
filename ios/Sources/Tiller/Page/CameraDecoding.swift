import CoreGraphics
import Foundation
import ImageIO
import TillerMobile
import TillerPhone

func cameraPictures(within limits: PictureLimits) -> CameraMaking<CGImage> {
    { bits, largestSide in
        switch bits {
        case .encoded(let data): decoded(data, within: limits, largestSide: largestSide)
        case .rgba(let data, let width, let height): image(of: data, width: width, height: height)
        }
    }
}

private func decoded(_ data: Data, within limits: PictureLimits, largestSide: Int) -> CGImage? {
    let options =
        [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: largestSide,
        ] as [CFString: Any] as CFDictionary

    guard let file = CGImageSourceCreateWithData(data as CFData, nil),
        let facts = CGImageSourceCopyPropertiesAtIndex(file, 0, nil) as? [CFString: Any],
        let width = facts[kCGImagePropertyPixelWidth] as? Int,
        let height = facts[kCGImagePropertyPixelHeight] as? Int,
        limits.fits(width: width, height: height)
    else { return nil }

    return CGImageSourceCreateThumbnailAtIndex(file, 0, options)
}

private func image(of rgba: Data, width: Int, height: Int) -> CGImage? {
    guard let provider = CGDataProvider(data: rgba as CFData),
        let space = CGColorSpace(name: CGColorSpace.sRGB)
    else { return nil }

    return CGImage(
        width: width,
        height: height,
        bitsPerComponent: 8,
        bitsPerPixel: 32,
        bytesPerRow: width * 4,
        space: space,
        bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
        provider: provider,
        decode: nil,
        shouldInterpolate: true,
        intent: .defaultIntent
    )
}
