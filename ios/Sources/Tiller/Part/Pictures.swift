import ImageIO
import TillerMobile
import TillerPhone
import UIKit

@MainActor
final class Pictures {
    static let shared = Pictures()

    private let kept = NSCache<NSString, UIImage>()

    private init() {
        kept.countLimit = 48
    }

    func alreadyHere(_ path: String, from source: PictureSource) -> UIImage? {
        kept.object(forKey: name(path, source))
    }

    func atThePrinter(_ path: String, from source: PictureSource) async -> UIImage? {
        if let picture = alreadyHere(path, from: source) {
            return picture
        }

        let picture = await picture(at: ShownAddress(address: path, isAtThePrinter: true), from: source)

        if let picture {
            kept.setObject(picture, forKey: name(path, source))
        }

        return picture
    }

    private func name(_ path: String, _ source: PictureSource) -> NSString {
        source.address(of: ShownAddress(address: path, isAtThePrinter: true)) as NSString
    }
}

@concurrent
func picture(
    at place: ShownAddress,
    from source: PictureSource,
    turned turn: PictureTurn = .upright
) async -> UIImage? {
    guard let data = await source.bytes(of: place) else { return nil }

    return decode(data, within: source.limits, turned: turn)
}

private func decode(_ data: Data, within limits: PictureLimits, turned turn: PictureTurn) -> UIImage? {
    let options = [kCGImageSourceShouldCacheImmediately: true] as CFDictionary

    guard let file = CGImageSourceCreateWithData(data as CFData, nil),
        let facts = CGImageSourceCopyPropertiesAtIndex(file, 0, nil) as? [CFString: Any],
        let width = facts[kCGImagePropertyPixelWidth] as? Int,
        let height = facts[kCGImagePropertyPixelHeight] as? Int,
        limits.fits(width: width, height: height),
        let picture = CGImageSourceCreateImageAtIndex(file, 0, options)
    else { return nil }

    return UIImage(cgImage: picture, scale: 1, orientation: UIImage.Orientation(turn))
}

extension UIImage.Orientation {
    fileprivate init(_ turn: PictureTurn) {
        self =
            switch turn {
            case .upright: .up
            case .mirrored: .upMirrored
            case .upsideDown: .down
            case .upsideDownMirrored: .downMirrored
            case .leftMirrored: .leftMirrored
            case .right: .right
            case .rightMirrored: .rightMirrored
            case .left: .left
            }
    }
}
