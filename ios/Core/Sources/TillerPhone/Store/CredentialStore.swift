import Foundation

protocol CredentialKeeping: Sendable {
    func readResult(id: String) -> CredentialRead
    func write(_ credential: String?, id: String) -> Bool
}

enum CredentialRead: Sendable {
    case absent
    case kept(String)
    case unreadable
}

extension CredentialKeeping {
    func read(id: String) -> String? {
        guard case .kept(let text) = readResult(id: id) else { return nil }

        return text
    }
}

final class MemoryCredentialStore: CredentialKeeping, @unchecked Sendable {
    private let kept = Guarded<[String: String]>([:])

    func readResult(id: String) -> CredentialRead {
        kept.with { $0[id] }.map(CredentialRead.kept) ?? .absent
    }

    func write(_ credential: String?, id: String) -> Bool {
        kept.with { $0[id] = credential }

        return true
    }
}

#if canImport(Security)
    import Security

    final class KeychainCredentialStore: CredentialKeeping, @unchecked Sendable {
        private let service = "tiller.phone.credentials"

        func readResult(id: String) -> CredentialRead {
            var result: CFTypeRef?
            let status = SecItemCopyMatching(query(id: id, returnsData: true) as CFDictionary, &result)

            if status == errSecItemNotFound { return .absent }

            guard status == errSecSuccess, let data = result as? Data,
                let text = String(data: data, encoding: .utf8)
            else { return .unreadable }

            return .kept(text)
        }

        func write(_ credential: String?, id: String) -> Bool {
            let item = query(id: id, returnsData: false)

            guard let credential else {
                let removed = SecItemDelete(item as CFDictionary)

                return removed == errSecSuccess || removed == errSecItemNotFound
            }

            let data = Data(credential.utf8)
            let changed = SecItemUpdate(item as CFDictionary, [kSecValueData as String: data] as CFDictionary)

            if changed == errSecSuccess { return true }
            if changed != errSecItemNotFound { return false }

            let values = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: id,
                kSecValueData as String: data,
                kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
            ] as CFDictionary

            return SecItemAdd(values, nil) == errSecSuccess
        }

        private func query(id: String, returnsData: Bool) -> [String: Any] {
            var query: [String: Any] = [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: id,
            ]

            if returnsData {
                query[kSecReturnData as String] = true
            }

            return query
        }
    }
#endif

func credentialStore() -> any CredentialKeeping {
    #if canImport(Security)
        KeychainCredentialStore()
    #else
        MemoryCredentialStore()
    #endif
}
