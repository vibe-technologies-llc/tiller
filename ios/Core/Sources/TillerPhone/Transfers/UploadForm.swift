import Foundation
import TillerMobile

struct UploadForm: Sendable {
    private static let piece = 64 * 1024

    let before: Data
    let after: Data
    let contentType: String

    init(fields: [PrinterFormField], name: String) {
        let boundary = "tiller-\(UUID().uuidString.replacingOccurrences(of: "-", with: ""))"
        let disposition = "--\(boundary)\r\nContent-Disposition: form-data; name="
        let parts = fields.map { "\(disposition)\"\($0.name)\"\r\n\r\n\($0.value)\r\n" }.joined()
        let file = """
            \(disposition)"file"; filename="\(Self.inAHeader(name))"\r\n\
            Content-Type: application/octet-stream\r\n\r\n
            """

        before = Data((parts + file).utf8)
        after = Data("\r\n--\(boundary)--\r\n".utf8)
        contentType = "multipart/form-data; boundary=\(boundary)"
    }

    func length(with size: UInt64) -> UInt64 {
        UInt64(before.count + after.count) + size
    }

    static func inAHeader(_ name: String) -> String {
        name.unicodeScalars.map { scalar in
            switch scalar {
            case "\"": "%22"
            case "\r": "%0D"
            case "\n": "%0A"
            default: String(scalar)
            }
        }.joined()
    }

    func write(from source: URL, size: UInt64, to target: URL, isCalledOff: () -> Bool) throws(FormFault) {
        guard let input = InputStream(url: source), let output = OutputStream(url: target, append: false) else {
            throw .unreadable
        }

        input.open()
        output.open()

        defer {
            input.close()
            output.close()
        }

        guard input.streamStatus != .error else { throw .unreadable }

        var buffer = [UInt8](repeating: 0, count: Self.piece)
        var read: UInt64 = 0

        try put([UInt8](before), before.count, into: output)

        while read < size {
            guard !isCalledOff() else { throw .calledOff }

            let count = input.read(&buffer, maxLength: Int(min(UInt64(buffer.count), size - read)))

            guard count > 0 else { throw .unreadable }

            try put(buffer, count, into: output)
            read += UInt64(count)
        }

        guard input.read(&buffer, maxLength: 1) == 0 else { throw .unreadable }

        try put([UInt8](after), after.count, into: output)
    }

    private func put(_ bytes: [UInt8], _ count: Int, into output: OutputStream) throws(FormFault) {
        var written = 0

        while written < count {
            let step = bytes.withUnsafeBufferPointer { pointer in
                pointer.baseAddress.map { output.write($0 + written, maxLength: count - written) } ?? -1
            }

            guard step > 0 else { throw .unwritable }

            written += step
        }
    }
}

enum FormFault: Error {
    case unreadable
    case unwritable
    case calledOff
}
