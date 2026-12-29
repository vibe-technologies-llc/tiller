import Foundation
import TillerMobile

public enum CameraBits: Equatable, Sendable {
    case encoded(Data)
    case rgba(Data, width: Int, height: Int)

    static let bytesOfAPixel = 4

    init?(_ picture: ShownCameraPicture, within limits: PictureLimits) {
        switch picture {
        case .jpeg(let bytes):
            guard !bytes.isEmpty, UInt64(bytes.count) <= UInt64(limits.bytes) else { return nil }

            self = .encoded(bytes)

        case .pixels(let width, let height, let rgba):
            let (row, rowIsTooLong) = Int(width).multipliedReportingOverflow(by: Self.bytesOfAPixel)
            let (whole, isTooLarge) = row.multipliedReportingOverflow(by: Int(height))

            guard width > 0, height > 0, !rowIsTooLong, !isTooLarge, rgba.count == whole else { return nil }

            self = .rgba(rgba, width: Int(width), height: Int(height))
        }
    }
}
