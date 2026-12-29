import Foundation
import Observation
import TillerMobile

@MainActor
@Observable
public final class Line {
    public let saved: SavedPrinter
    public let showing: Showing
    public let presses: Presses
    public let pictures: PictureSource
    public let viewing: Viewing
    public let logs: LogSource
    public let transfers: Transfers

    public private(set) var troubleOfConnecting: String?
    public internal(set) var troubleOfSignIn: String?
    let keptCredentialWasRejected: Bool

    private let wire: LetGoOn<PrinterConnection>
    private let hands: Hands
    private let pressing = Hand("pressing")
    private let handOver = HandOver()
    private let told: (Line, PrinterArea) -> Void

    public var printer: PrinterConnection {
        wire.held
    }

    init(
        _ saved: SavedPrinter,
        hands: Hands,
        keptCredential: String? = nil,
        downloads: DownloadFolder,
        told: @escaping (Line, PrinterArea) -> Void
    ) throws {
        let credential = keptCredential.flatMap { try? PrinterCredential.fromWhatWasKept(text: $0) }
        keptCredentialWasRejected = keptCredential != nil && credential == nil
        let printer = try PrinterConnection(
            name: saved.name,
            address: saved.address,
            away: nil,
            credential: credential,
            pass: nil,
            likeness: saved.likeness,
            listener: handOver
        )
        let wire = LetGoOn(hands.keeping, printer)

        if let authority = saved.authority {
            try printer.trustTheKeptAuthorities(pem: authority)
        }

        try Self.keepTheTime(of: printer)
        printer.readSettings()

        self.saved = saved
        self.hands = hands
        self.told = told
        self.wire = wire
        showing = Showing(wire)
        presses = Presses(
            inOrder: pressing,
            press: { try wire.held.press(action: $0, agreedTo: $1) },
            questionNow: { try? wire.held.offer(action: $0).question }
        )
        pictures = PictureSource(
            authority: saved.authority,
            addressOf: { wire.held.urlOf(place: $0) },
            addressOfPrinter: { wire.held.urlForPicture(place: $0) }
        )
        viewing = Viewing(wire, authority: saved.authority, pictures: pictures)
        logs = LogSource(pictures: pictures)
        transfers = Transfers(wire, authority: saved.authority, folder: downloads)

        presses.afterwards = { [weak self] in self?.showing.readWhatIsPressed() }
        handOver.read = { [weak self] in self?.hear($0) }
    }

    deinit {
        pressing.finish()
    }

    public func stop() {
        hands.stopping.run { [wire] in _ = wire.held.emergencyStop() }
        presses.decline()
    }

    public func lookNow() {
        ask { $0.checkNow() }
    }

    public func ask(_ question: @escaping @Sendable (PrinterConnection) -> Void) {
        pressing.run { [wire] in question(wire.held) }
    }

    public func save(
        _ form: @escaping @Sendable () -> Pressed?,
        answered: @escaping @MainActor @Sendable () -> Void
    ) {
        pressing.run {
            _ = form()

            onMain(answered)
        }
    }

    public func forgetTheCode(_ done: @escaping @MainActor @Sendable () -> Void = {}) {
        pressing.run { [wire] in
            wire.held.forgetTheCode()
            onMain(done)
        }
    }

    public func readTheHistory() {
        ask { [newest = showing.printsWanted] in $0.readHistory(newest: newest) }
    }

    public func showMorePrints() {
        if showing.wantsMorePrints() {
            readTheHistory()
        }
    }

    public func readTheTimelapse() {
        ask { [films = showing.filmsWanted] in $0.readTimelapse(films: films) }
    }

    public func readTheLights() {
        ask { $0.readLights() }
    }

    public func showMoreFilms() {
        if showing.wantsMoreFilms() {
            readTheTimelapse()
        }
    }

    public func send(_ text: String, answered: @escaping @MainActor @Sendable (Pressed) -> Void) {
        ask { printer in
            let answer = printer.sendTyped(text: text)

            onMain { answered(answer) }
        }
    }

    func connect() {
        hands.keeping.run { [self, wire] in
            let answer = Result {
                try Self.keepTheTime(of: wire.held)
                try wire.held.connect()
                wire.held.checkNow()
            }

            onMain { [self] in hear(connecting: answer) }
        }
    }

    func disconnect(_ done: @escaping @Sendable () -> Void = {}) {
        transfers.breakOff()

        hands.keeping.run { [wire, hands] in
            hands.stopping.waitForWhatWasAsked()
            wire.held.disconnect()
            done()
        }
    }

    func leave() {
        handOver.read = { _ in }
        viewing.close()
        transfers.leave()
        logs.close()
        pictures.close()
        disconnect { [pressing] in pressing.finish() }
    }

    private nonisolated static func keepTheTime(of printer: PrinterConnection) throws {
        try printer.keepTimeOf(changes: changesOf(.current, around: Date()))
    }

    private func hear(connecting answer: Result<Void, any Error>) {
        switch answer {
        case .success:
            troubleOfConnecting = nil
            viewing.connectionIsAnew()

        case .failure(let error): troubleOfConnecting = wordsOf(error)
        }
    }

    private func hear(_ areas: Set<PrinterArea>) {
        for area in areas {
            showing.read(area)

            switch area {
            case .questions: presses.lookAgain()
            case .viewer: viewing.pageChanged()
            case .picture: viewing.pictureChanged()
            default: break
            }

            if [.standing, .files, .print].contains(area) {
                transfers.goOn()
            }

            told(self, area)
        }
    }
}
