enum StoreFault: Error, Equatable {
    case versionMissing
    case unknownVersion(found: Int, newest: Int)
    case notRenamed(code: Int32)
}
