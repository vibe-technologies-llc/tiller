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
    public private(set) var question: ShownQuestion?

    var addressToCarry: @Sendable (String) -> String?
    var freeSpace: @Sendable (URL) -> UInt64? = { DownloadFolder.freeSpace(beside: $0) }

    private let wire: LetGoOn<PrinterConnection>
    private let boundary: PrinterTransfers
    private let authority: String?
    private let folder: DownloadFolder
    private var underWay: [PrinterTransferId: DownloadJob] = [:]
    private var toSend: [PrinterTransferId: String] = [:]
    private var sending: [PrinterTransferId: UploadJob] = [:]
    private let reading = DispatchQueue(label: "tiller.uploads.reading", qos: .userInitiated)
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

    public func listPhoneFiles(_ done: @escaping @MainActor @Sendable ([PhoneFile]) -> Void) {
        reading.async { [folder] in
            let found = folder.listed()

            onMain { done(found) }
        }
    }

    public func upload(_ paths: [String], into printerFolder: String) {
        let before = breaks

        reading.async { [self, folder] in
            let found = paths.map { path in
                (path: path, size: folder.regularFile(at: path)?.size)
            }

            onMain { [self] in take(found, into: printerFolder, askedAt: before) }
        }
    }

    public func answer(isAgreed: Bool) {
        boundary.answer(isAgreed: isAgreed)
        readAgain()
        goOn()
    }

    public func callOff(_ id: PrinterTransferId) {
        if let job = underWay[id] {
            guard job.callOff() else { return }

            underWay[id] = nil
        }

        if let job = sending[id] {
            guard job.callOff() else { return }

            sending[id] = nil
        }

        toSend[id] = nil
        boundary.callOff(id: id)
        readAgain()
        goOn()
    }

    func goOn() {
        guard !isLeft, !toSend.isEmpty else { return }

        if let haul = boundary.goOn() {
            send(haul)
        }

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

        for id in toSend.keys where sending[id]?.callOff() != false {
            sending[id] = nil
            toSend[id] = nil
            boundary.gaveUp(id: id, trouble: .lost, isLeftBehind: false)
        }

        readAgain()
    }

    func leave() {
        isLeft = true
        breakOff()
    }

    private func take(_ found: [(path: String, size: UInt64?)], into printerFolder: String, askedAt before: Int) {
        guard !isLeft else { return }

        for file in found {
            let name = URL(fileURLWithPath: file.path).lastPathComponent

            guard let size = file.size else {
                boundary.cannotBeRead(name: name)
                continue
            }

            guard let id = try? boundary.add(folder: printerFolder, name: name, size: size) else { continue }

            if before != breaks {
                boundary.gaveUp(id: id, trouble: .lost, isLeftBehind: false)
            } else {
                toSend[id] = file.path
            }
        }

        readAgain()
        goOn()
    }

    private func send(_ haul: PrinterHaul) {
        let id = haul.id

        guard let path = toSend[id] else {
            boundary.gaveUp(id: id, trouble: .unreadable, isLeftBehind: false)
            return
        }

        let wire = wire
        let address = haul.address
        let addressToCarry = addressToCarry
        let job = UploadJob(
            haul: haul,
            source: UploadSource(folder: folder, path: path, freeSpace: freeSpace),
            authority: authority,
            request: { Self.request(to: address, needsAToken: true, wire: wire, carry: addressToCarry) },
            moved: { [weak self] bytes in onMain { self?.hasMoved(id, bytes) } },
            ended: { [weak self] sent in onMain { self?.end(id, sent) } }
        )

        sending[id] = job
        job.begin()
    }

    private nonisolated static func request(
        to address: String,
        needsAToken: Bool,
        wire: LetGoOn<PrinterConnection>,
        carry: @Sendable (String) -> String?
    ) -> URLRequest? {
        let carried = needsAToken ? carry(address) : address

        guard let carried, let url = URL(string: carried) else { return nil }

        var request = URLRequest(url: url)

        for header in wire.held.headersForUrl(url: carried) {
            request.setValue(header.value, forHTTPHeaderField: header.name)
        }

        return request
    }

    private func end(_ id: PrinterTransferId, _ sent: Sent) {
        guard sending[id] != nil else { return }

        sending[id] = nil
        toSend[id] = nil

        switch sent {
        case .answered(let status, let body):
            boundary.answered(id: id, status: status, body: body, isLeftBehind: false)

        case .lost: boundary.gaveUp(id: id, trouble: .lost, isLeftBehind: false)
        case .unreadable: boundary.gaveUp(id: id, trouble: .unreadable, isLeftBehind: false)
        case .unwritable: boundary.gaveUp(id: id, trouble: .unwritable, isLeftBehind: false)
        case .noRoom: boundary.gaveUp(id: id, trouble: .noRoom, isLeftBehind: false)
        case .calledOff: break
        }

        readAgain()
        goOn()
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
                Self.request(to: address, needsAToken: needsAToken, wire: wire, carry: addressToCarry)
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
        question = boundary.question()

        let open = Set(shown.rows.filter(\.canBeCalledOff).map(\.id))

        toSend = toSend.filter { open.contains($0.key) }
    }
}
