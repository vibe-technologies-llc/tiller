import Foundation
import Observation
import TillerMobile

@MainActor
@Observable
public final class Desk {
    public private(set) var kept: Kept
    public private(set) var cannotBeRead: Bool
    public private(set) var isNotSaved = false
    public private(set) var line: Line?
    public private(set) var troubleOfOpening: String?
    public private(set) var isOpening = false
    public private(set) var lookChanged = 0
    public private(set) var leaving: ShownQuestion?
    public private(set) var arrived: Arrived?

    public let look: PrinterLook

    private let hands = Hands()
    private let store: PrinterStore
    private let credentials: any CredentialKeeping
    private let downloads: DownloadFolder
    private let arriving = DispatchQueue(label: "tiller.arriving", qos: .userInitiated)
    private let signInWords = keptSignInWords()
    private var openingGeneration = 0
    private var isInFront = false
    private var onceLeft: (@MainActor () -> Void)?

    public convenience init(folder: URL, downloads: URL? = nil) {
        self.init(folder: folder, credentials: credentialStore(), downloads: downloads)
    }

    init(folder: URL, credentials: any CredentialKeeping, downloads: URL? = nil) {
        let store = PrinterStore(folder.appendingPathComponent("printers.json"))
        let read = store.read()

        self.store = store
        self.credentials = credentials
        kept = read ?? Kept()
        cannotBeRead = read == nil
        look = PrinterLook.fromWhatWasKept(text: read?.look ?? "")
        self.downloads = DownloadFolder(
            documents: downloads ?? folder.appendingPathComponent("downloads"),
            unfinished: folder.appendingPathComponent("unfinished")
        )

        hands.keeping.run { [unfinished = self.downloads] in unfinished.forgetTheUnfinished() }
        openTheKeptOne()
    }

    public func comesToTheFront() {
        if isInFront {
            line?.lookNow()
        } else {
            isInFront = true
            line?.connect()
        }
    }

    public func goesToTheBack(_ done: @escaping @MainActor @Sendable () -> Void = {}) {
        isInFront = false

        if let line {
            line.disconnect { onMain(done) }
        } else {
            hands.keeping.run { onMain(done) }
        }
    }

    public func takeIn(_ url: URL) {
        guard url.isFileURL else { return }

        hands.keeping.run { [self, arriving, folder = downloads] in
            arriving.async { [self] in
                let taken = Result { try reachingInto(url) { try folder.takeIn($0) } }

                onMain { [self] in hear(arrival: taken) }
            }
        }
    }

    public func forgetTheArrived() {
        arrived = nil
    }

    private func hear(arrival: Result<String, any Error>) {
        var now = arrived ?? Arrived()

        switch arrival {
        case .success(let path): now.paths.append(path)
        case .failure(ArrivalFault.noRoom): now.trouble = Arrived.noRoom
        case .failure: now.trouble = Arrived.unreadable
        }

        arrived = now
    }

    public func open(_ printer: SavedPrinter) {
        if line?.saved.id != printer.id {
            unlessItStopsTransfers { [self] in
                keep { $0.open = printer.id }
                openTheKeptOne()
            }
        }
    }

    public func add(name: String, address: String, authority: String?) {
        let printer = SavedPrinter(id: UUID().uuidString, name: name, address: address, authority: authority)

        keep { $0.printers.append(printer) }
        unlessItStopsTransfers { [self] in
            keep { $0.open = printer.id }
            openTheKeptOne()
        }
    }

    public func change(_ printer: SavedPrinter) {
        let before = kept.printers.first { $0.id == printer.id }
        let keepIt: @MainActor () -> Void = { [self] in
            if before?.address != printer.address {
                forgetCredential(id: printer.id)
            }

            keep { $0.printers = $0.printers.map { $0.id == printer.id ? printer : $0 } }
        }

        if kept.open == printer.id {
            unlessItStopsTransfers { [self] in
                keepIt()
                openTheKeptOne()
            }
        } else {
            keepIt()
        }
    }

    public func remove(_ printer: SavedPrinter) {
        let isOpen = kept.open == printer.id
        let removeIt: @MainActor () -> Void = { [self] in
            forgetCredential(id: printer.id)
            keep {
                $0.printers.removeAll { $0.id == printer.id }

                if isOpen {
                    $0.open = $0.printers.first?.id
                }
            }

            if isOpen {
                openTheKeptOne()
            }
        }

        if isOpen {
            unlessItStopsTransfers(removeIt)
        } else {
            removeIt()
        }
    }

    public func leaveAnyway() {
        let act = onceLeft

        keepTheTransfers()
        act?()
    }

    public func keepTheTransfers() {
        onceLeft = nil
        leaving = nil
    }

    private func unlessItStopsTransfers(_ act: @escaping @MainActor () -> Void) {
        if let question = line?.transfers.stopping() {
            leaving = question
            onceLeft = act
        } else {
            keepTheTransfers()
            act()
        }
    }

    public func startANewList() {
        hands.keeping.run { [self, store] in
            let isAside = store.putAsideWhatCannotBeRead()

            onMain { [self] in
                cannotBeRead = !isAside
                keep { _ in }
            }
        }
    }

    public func choose(look index: Int, isDarkAround: Bool) {
        look.choose(index: UInt32(index), isDarkAround: isDarkAround)
        keepTheLook()
    }

    public func pick(theme id: String) {
        guard let line else { return }

        line.ask { [look, weak self] printer in
            _ = look.pick(printer: printer, id: id)

            onMain { self?.keepTheLook() }
        }
    }

    func afterWhatIsBeingKept(_ done: @escaping @Sendable () -> Void) {
        hands.keeping.run(done)
    }

    private func openTheKeptOne() {
        openingGeneration += 1
        let generation = openingGeneration

        if let line {
            keepWhatItHolds(line)
            line.leave()
        }

        line = nil
        troubleOfOpening = nil
        isOpening = false

        guard let printer = kept.printers.first(where: { $0.id == kept.open }) else { return }

        isOpening = true
        hands.keeping.run { [self, credentials] in
            let read = credentials.readResult(id: printer.id)

            if case .unreadable = read {
                _ = credentials.write(nil, id: printer.id)
            }

            onMain { [self] in
                if generation == openingGeneration {
                    open(printer, with: read)
                }
            }
        }
    }

    private func open(_ printer: SavedPrinter, with read: CredentialRead) {
        let credential: String? = if case .kept(let text) = read { text } else { nil }

        isOpening = false

        do {
            let opened = try Line(printer, hands: hands, keptCredential: credential, downloads: downloads) {
                [weak self] in self?.hear($0, $1)
            }

            if opened.keptCredentialWasRejected {
                forgetCredential(id: printer.id)
            }

            if case .unreadable = read {
                opened.troubleOfSignIn = signInWords.unreadable
            } else if opened.keptCredentialWasRejected {
                opened.troubleOfSignIn = signInWords.unreadable
            }

            line = opened
        } catch {
            troubleOfOpening = wordsOf(error)
        }

        if isInFront {
            line?.connect()
        }
    }

    func hear(_ line: Line, _ area: PrinterArea) {
        if area == .likeness {
            keepTheLikeness(of: line)
        } else if area == .credential {
            keepCredential(of: line)
        } else if area == .settings, look.follow(printer: line.printer) {
            keepTheLook()
        }
    }

    private func keepTheLikeness(of line: Line) {
        guard let likeness = line.printer.likeness(),
            let index = kept.printers.firstIndex(where: { $0.id == line.saved.id }),
            kept.printers[index].likeness != likeness
        else { return }

        keep { $0.printers[index].likeness = likeness }
    }

    private func keepTheLook() {
        lookChanged += 1
        keep { $0.look = look.toBeKept() }
    }

    private func keepWhatItHolds(_ line: Line) {
        if line.printer.credentialToBeKept() != nil {
            keepCredential(of: line)
        }
    }

    private func keepCredential(of line: Line) {
        let saved = line.saved

        guard kept.printers.contains(where: { $0.id == saved.id && $0.address == saved.address }) else { return }

        let credential = line.printer.credentialToBeKept()

        hands.keeping.run { [self, credentials] in
            let isKept = credentials.write(credential, id: saved.id)

            onMain { [self] in
                if !isKept {
                    line.troubleOfSignIn = signInWords.notKept
                } else if credential != nil {
                    line.troubleOfSignIn = nil
                }
            }
        }
    }

    private func forgetCredential(id: String) {
        hands.keeping.run { [credentials] in _ = credentials.write(nil, id: id) }
    }

    private func keep(_ change: (inout Kept) -> Void) {
        change(&kept)

        hands.keeping.run { [self, store, kept] in
            let isSaved = store.write(kept)

            onMain { [self] in isNotSaved = !isSaved }
        }
    }
}
