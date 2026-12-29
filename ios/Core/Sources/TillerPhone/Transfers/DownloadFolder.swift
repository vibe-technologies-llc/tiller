import Foundation

struct DownloadFolder: Sendable {
    private static let nameless = "download"
    private static let longestName = 200
    private static let placing = Guarded(())

    let documents: URL
    let unfinished: URL

    func forgetTheUnfinished() {
        try? FileManager.default.removeItem(at: unfinished)
    }

    func startAPartial() -> URL? {
        let partial = unfinished.appendingPathComponent("\(UUID().uuidString).part")

        do {
            try FileManager.default.createDirectory(at: unfinished, withIntermediateDirectories: true)
        } catch {
            return nil
        }

        return FileManager.default.createFile(atPath: partial.path, contents: nil) ? partial : nil
    }

    func place(_ partial: URL, as wanted: String) throws -> String {
        let name = Self.safeName(wanted)

        try FileManager.default.createDirectory(at: documents, withIntermediateDirectories: true)

        return try Self.placing.with { _ in
            let free = freeName(for: name)

            try FileManager.default.moveItem(at: partial, to: documents.appendingPathComponent(free))

            return free
        }
    }

    static func safeName(_ name: String) -> String {
        let last = name.split { $0 == "/" || $0 == "\\" }.last ?? ""
        let printable = String(String.UnicodeScalarView(last.unicodeScalars.filter { !isControl($0) }))
        let visible = printable.replacingOccurrences(of: ":", with: "-")
            .drop { $0 == "." || $0.isWhitespace }
        let trimmed = String(visible).trimmingCharacters(in: .whitespaces)

        return trimmed.isEmpty ? nameless : shortened(trimmed)
    }

    private static func isControl(_ scalar: Unicode.Scalar) -> Bool {
        scalar.properties.generalCategory == .control || scalar.properties.generalCategory == .format
    }

    private static func parts(of name: String) -> (stem: String, ending: String) {
        guard let dot = name.lastIndex(of: "."), dot != name.startIndex else { return (name, "") }

        return (String(name[..<dot]), String(name[dot...]))
    }

    private static func shortened(_ name: String) -> String {
        var (stem, ending) = parts(of: name)

        if ending.utf8.count > longestName / 2 {
            (stem, ending) = (name, "")
        }

        while stem.utf8.count + ending.utf8.count > longestName {
            stem.removeLast()
        }

        return stem + ending
    }

    private func freeName(for name: String) -> String {
        let (stem, ending) = Self.parts(of: name)
        var candidate = name
        var number = 1

        while FileManager.default.fileExists(atPath: documents.appendingPathComponent(candidate).path) {
            number += 1
            candidate = "\(stem) \(number)\(ending)"
        }

        return candidate
    }
}
