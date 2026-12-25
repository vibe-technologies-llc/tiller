import Foundation

private let beginning = "-----BEGIN CERTIFICATE-----"
private let end = "-----END CERTIFICATE-----"

func certificatesIn(_ pem: String) -> [Data] {
    pem.components(separatedBy: beginning).dropFirst().compactMap { piece in
        piece.components(separatedBy: end).first.flatMap {
            Data(base64Encoded: $0, options: .ignoreUnknownCharacters)
        }
    }
}

#if canImport(Security)
    import Security

    func isTrusted(_ server: SecTrust, by authority: String) -> Bool {
        let own = certificatesIn(authority).compactMap { SecCertificateCreateWithData(nil, $0 as CFData) }

        return SecTrustSetAnchorCertificates(server, own as CFArray) == errSecSuccess
            && SecTrustSetAnchorCertificatesOnly(server, false) == errSecSuccess
            && SecTrustEvaluateWithError(server, nil)
    }
#endif
