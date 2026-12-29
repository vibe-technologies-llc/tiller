import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

final class PictureReader: NSObject, URLSessionDataDelegate {
    private let readings = Guarded<[Int: any Reading]>([:])
    private let authority: String?

    init(authority: String?) {
        self.authority = authority
    }

    func begin(_ reading: any Reading, _ task: URLSessionDataTask) {
        readings.with { $0[task.taskIdentifier] = reading }
        task.resume()
    }

    func urlSession(
        _ session: URLSession,
        dataTask: URLSessionDataTask,
        didReceive response: URLResponse,
        completionHandler: @escaping @Sendable (URLSession.ResponseDisposition) -> Void
    ) {
        let status = (response as? HTTPURLResponse)?.statusCode
        let isWanted = readings.with {
            $0[dataTask.taskIdentifier]?.accepts(status: status, expected: response.expectedContentLength) == true
        }

        completionHandler(isWanted ? .allow : .cancel)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        let isWanted = readings.with { $0[dataTask.taskIdentifier]?.takes(data) == true }

        if !isWanted {
            dataTask.cancel()
        }
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        didSendBodyData bytesSent: Int64,
        totalBytesSent: Int64,
        totalBytesExpectedToSend: Int64
    ) {
        readings.with { $0[task.taskIdentifier]?.sent(totalBytesSent) }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        let reading = readings.with { $0.removeValue(forKey: task.taskIdentifier) }

        reading?.ends(isWhole: error == nil)
    }

    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping @Sendable (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }

    #if canImport(Security)
        func urlSession(
            _ session: URLSession,
            task: URLSessionTask,
            didReceive challenge: URLAuthenticationChallenge,
            completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
        ) {
            let isAtThePrinter = readings.with { $0[task.taskIdentifier]?.isAtThePrinter == true }

            guard isAtThePrinter, let authority, let server = challenge.protectionSpace.serverTrust else {
                completionHandler(.performDefaultHandling, nil)
                return
            }

            if isTrusted(server, by: authority) {
                completionHandler(.useCredential, URLCredential(trust: server))
            } else {
                completionHandler(.cancelAuthenticationChallenge, nil)
            }
        }
    #endif
}
