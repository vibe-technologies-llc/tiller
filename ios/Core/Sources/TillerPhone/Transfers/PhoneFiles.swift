import Foundation

public struct PhoneFile: Equatable, Identifiable, Sendable {
    public let path: String
    public let name: String
    public let folder: String
    public let size: UInt64
    public let changed: Date

    public var id: String {
        path
    }
}

enum ArrivalFault: Error {
    case notAFile
    case noRoom
}

extension DownloadFolder {
    private static let inbox = "Inbox"
    private static let mostFoldersDeep = 16

    func listed() -> [PhoneFile] {
        var found: [PhoneFile] = []

        list(documents, under: [], into: &found)

        return found.sorted { ($1.changed, $0.path) < ($0.changed, $1.path) }
    }

    func regularFile(at path: String) -> (url: URL, size: UInt64)? {
        let parts = path.split(separator: "/", omittingEmptySubsequences: false).map(String.init)
        var url = documents

        guard !parts.contains(where: { $0.isEmpty || $0 == "." || $0 == ".." }) else { return nil }

        for (index, part) in parts.enumerated() {
            url.appendPathComponent(part)

            let wanted: FileAttributeType = index == parts.count - 1 ? .typeRegular : .typeDirectory

            guard let there = attributes(of: url), there[.type] as? FileAttributeType == wanted else { return nil }
        }

        return (url, attributes(of: url)?[.size] as? UInt64 ?? 0)
    }

    func takeIn(_ source: URL) throws -> String {
        let resolved = source.resolvingSymlinksInPath()

        guard attributes(of: resolved)?[.type] as? FileAttributeType == .typeRegular else { throw ArrivalFault.notAFile }

        let own = documents.resolvingSymlinksInPath().path + "/"
        let within = resolved.path.hasPrefix(own) ? String(resolved.path.dropFirst(own.count)) : nil
        let isInTheInbox = within?.hasPrefix(Self.inbox + "/") == true

        if let within, !isInTheInbox, !within.split(separator: "/").contains(where: { $0.hasPrefix(".") }) {
            return within
        }

        let placed = try copy(of: resolved, named: source.lastPathComponent)

        if isInTheInbox {
            try? FileManager.default.removeItem(at: resolved)
        }

        return placed
    }

    private func copy(of source: URL, named name: String) throws -> String {
        let partial = unfinished.appendingPathComponent("\(UUID().uuidString).part")

        defer { try? FileManager.default.removeItem(at: partial) }

        do {
            try FileManager.default.createDirectory(at: unfinished, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: source, to: partial)
            try FileManager.default.setAttributes([.modificationDate: Date()], ofItemAtPath: partial.path)

            return try place(partial, as: name)
        } catch {
            let size = attributes(of: source)?[.size] as? UInt64 ?? 0

            throw Self.freeSpace(beside: unfinished).map { $0 < size } == true ? ArrivalFault.noRoom : error
        }
    }

    static func freeSpace(beside url: URL) -> UInt64? {
        let there = try? FileManager.default.attributesOfFileSystem(forPath: url.deletingLastPathComponent().path)

        return there?[.systemFreeSize] as? UInt64
    }

    private func attributes(of url: URL) -> [FileAttributeKey: Any]? {
        try? FileManager.default.attributesOfItem(atPath: url.path)
    }

    private func list(_ folder: URL, under parts: [String], into found: inout [PhoneFile]) {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []

        for name in names where !name.hasPrefix(".") {
            let url = folder.appendingPathComponent(name)

            guard let there = attributes(of: url), url.path != unfinished.path else { continue }

            switch there[.type] as? FileAttributeType {
            case .typeDirectory? where parts.count < Self.mostFoldersDeep:
                list(url, under: parts + [name], into: &found)

            case .typeRegular?:
                found.append(
                    PhoneFile(
                        path: (parts + [name]).joined(separator: "/"),
                        name: name,
                        folder: parts.joined(separator: "/"),
                        size: there[.size] as? UInt64 ?? 0,
                        changed: there[.modificationDate] as? Date ?? .distantPast
                    ))

            default: break
            }
        }
    }
}
