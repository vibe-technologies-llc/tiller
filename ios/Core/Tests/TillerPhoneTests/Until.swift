import Foundation
import Testing

private let patience: Duration = .seconds(20)
private let aMoment: Duration = .milliseconds(10)

struct NeverCame: Error {
    let what: String
    let seenInstead: String
}

@MainActor
func until(
    _ what: String,
    within patience: Duration = patience,
    seen: @MainActor () -> String = { "" },
    _ holds: @MainActor () -> Bool
) async throws {
    let end = ContinuousClock.now + patience

    while !holds() {
        guard ContinuousClock.now < end else { throw NeverCame(what: what, seenInstead: seen()) }

        try await Task.sleep(for: aMoment)
    }
}

func aFolderOfItsOwn() throws -> URL {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("tiller-\(UUID().uuidString.prefix(8))")

    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)

    return folder
}
