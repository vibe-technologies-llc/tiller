import Foundation
import Observation
import TillerMobile

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

@MainActor
@Observable
public final class Transfers {
    public private(set) var shown: ShownTransfers
    public private(set) var savedAs: [PrinterTransferId: String] = [:]

    var addressToCarry: @Sendable (String) -> String?

    private let wire: LetGoOn<PrinterConnection>
    private let boundary: PrinterTransfers
    private let authority: String?
    private let folder: DownloadFolder
    private var underWay: [PrinterTransferId: DownloadJob] = [:]
    private var breaks = 0
    private var isLeft = false

    init(_ wire: LetGoOn<PrinterConnection>, authority: String?, folder: DownloadFolder) {
        let boundary = wire.held.transfers()

        self.wire = wire
        self.boundary = boundary
        self.authority = authority
        self.folder = folder
        shown = boundary.shown()
        addressToCarry = { wire.held.urlToCarry(address: $0) }
    }

    public func download(_ items: [String]) {
        switch wire.held.downloadWay(items: items) {
        case .direct(let file, _): downloadFile(file)
        case .pack(let items, let name): pack(items, name: name)
        case nil: break
        }
    }

    public func callOff(_ id: PrinterTransferId) {
        if let job = underWay[id] {
            guard job.callOff() else { return }

            underWay[id] = nil
        }

        boundary.callOff(id: id)
        readAgain()
    }

    public func putAway() {
        boundary.putAway()
        readAgain()
        savedAs = savedAs.filter { id, _ in shown.rows.contains { $0.id == id } }
    }

    public func stopping() -> ShownQuestion? {
        boundary.stopping()
    }

    func downloadFile(_ file: String) {
        guard let haul = try? boundary.download(file: file) else { return }

        carry(haul)
    }

    func breakOff() {
        breaks += 1

        for (id, job) in underWay where job.callOff() {
            underWay[id] = nil
            boundary.gaveUp(id: id, trouble: .lost, isLeftBehind: false)
        }

        readAgain()
    }

    func leave() {
        isLeft = true
        breakOff()
    }

    private func pack(_ items: [String], name: String) {
        let before = breaks

        DispatchQueue.global(qos: .userInitiated).async { [self, boundary] in
            let packed = try? boundary.pack(items: items, name: name)

            onMain { [self] in take(packed, askedAt: before) }
        }
    }

    private func take(_ packed: PrinterPack?, askedAt before: Int) {
        if case .ready(let haul) = packed {
            if before != breaks || isLeft {
                boundary.gaveUp(id: haul.id, trouble: .lost, isLeftBehind: false)
            } else {
                carry(haul)
            }
        }

        readAgain()
    }

    private func carry(_ haul: PrinterHaul) {
        let id = haul.id
        let wire = wire
        let address = haul.address
        let needsAToken = haul.needsAToken
        let addressToCarry = addressToCarry
        let job = DownloadJob(
            name: haul.name,
            folder: folder,
            authority: authority,
            request: {
                let carried = needsAToken ? addressToCarry(address) : address

                guard let carried, let url = URL(string: carried) else { return nil }

                var request = URLRequest(url: url)

                for header in wire.held.headersForUrl(url: carried) {
                    request.setValue(header.value, forHTTPHeaderField: header.name)
                }

                return request
            },
            moved: { [weak self] bytes in onMain { self?.hasMoved(id, bytes) } },
            ended: { [weak self] carried in onMain { self?.end(id, carried) } }
        )

        underWay[id] = job
        readAgain()
        job.begin()
    }

    private func hasMoved(_ id: PrinterTransferId, _ bytes: UInt64) {
        boundary.hasMoved(id: id, bytes: bytes)
        readAgain()
    }

    private func end(_ id: PrinterTransferId, _ carried: Carried) {
        underWay[id] = nil

        switch carried {
        case .saved(let name, let bytes):
            savedAs[id] = name
            boundary.hasMoved(id: id, bytes: bytes)
            boundary.answered(id: id, status: 200, body: Data(), isLeftBehind: false)

        case .refused(let status, let body):
            boundary.answered(id: id, status: status, body: body, isLeftBehind: false)

        case .lost(let bytes):
            boundary.hasMoved(id: id, bytes: bytes)
            boundary.gaveUp(id: id, trouble: .lost, isLeftBehind: false)

        case .unwritable:
            boundary.gaveUp(id: id, trouble: .unwritable, isLeftBehind: false)

        case .calledOff: break
        }

        readAgain()
    }

    private func readAgain() {
        shown = boundary.shown()
    }
}
