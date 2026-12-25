import Foundation

final class PrinterStore: Sendable {
    private let file: URL
    private let migrations: Migrations
    private let mayBeWritten = Guarded(false)

    init(_ file: URL, migrations: Migrations = .all) {
        self.file = file
        self.migrations = migrations
    }

    func read() -> Kept? {
        mayBeWritten.with { mayBeWritten in
            let isThere = FileManager.default.fileExists(atPath: file.path)
            let kept = isThere ? try? readFile() : Kept()

            mayBeWritten = kept != nil

            return kept
        }
    }

    func write(_ kept: Kept) -> Bool {
        mayBeWritten.with { mayBeWritten in
            guard mayBeWritten else { return false }

            do {
                try writeInOnePiece(written(kept))

                return true
            } catch {
                return false
            }
        }
    }

    func putAsideWhatCannotBeRead() -> Bool {
        mayBeWritten.with { mayBeWritten in
            let free = (1...).lazy
                .map { URL(fileURLWithPath: "\(self.file.path).unread-\($0)") }
                .first { !FileManager.default.fileExists(atPath: $0.path) }

            guard let free else { return false }

            do {
                try move(file, to: free)
                mayBeWritten = true

                return true
            } catch {
                return false
            }
        }
    }

    private func readFile() throws -> Kept {
        let fields = try JSONSerialization.jsonObject(with: Data(contentsOf: file)) as? Migrations.Fields
        let newest = try migrations.bringUpToDate(fields ?? [:])

        return try JSONDecoder().decode(Kept.self, from: JSONSerialization.data(withJSONObject: newest))
    }

    private func written(_ kept: Kept) throws -> Data {
        let fields = try JSONSerialization.jsonObject(with: JSONEncoder().encode(kept)) as? Migrations.Fields
        let numbered = (fields ?? [:]).merging([Migrations.version: migrations.newest]) { $1 }

        return try JSONSerialization.data(withJSONObject: numbered, options: [.prettyPrinted, .sortedKeys])
    }

    private func writeInOnePiece(_ data: Data) throws {
        let unfinished = URL(fileURLWithPath: "\(file.path).new")

        try makeAFolderLeftOutOfBackups(file.deletingLastPathComponent())
        try data.write(to: unfinished)

        let stream = try FileHandle(forUpdating: unfinished)

        defer { try? stream.close() }

        try stream.synchronize()
        try move(unfinished, to: file)
    }

    private func makeAFolderLeftOutOfBackups(_ folder: URL) throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)

        #if canImport(Darwin)
            var folder = folder
            var values = URLResourceValues()

            values.isExcludedFromBackup = true
            try folder.setResourceValues(values)
        #endif
    }

    private func move(_ from: URL, to: URL) throws {
        if rename(from.path, to.path) != 0 {
            throw StoreFault.notRenamed(code: errno)
        }
    }
}
