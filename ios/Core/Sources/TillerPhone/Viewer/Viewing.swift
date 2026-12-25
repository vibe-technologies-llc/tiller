import Observation
import TillerMobile

@MainActor
@Observable
public final class Viewing {
    public private(set) var page: ShownViewerPage?
    public private(set) var frame: ViewerFrame?
    public private(set) var named: String?

    let piecesRead = Guarded(0)

    private let wire: LetGoOn<PrinterConnection>
    private let authority: String?
    private let pictures: PictureSource
    private let hand = Hand("viewing")
    private let fetch = Guarded<FileFetch?>(nil)
    private var wish: PictureWish?
    private var isCopying = false
    private var isStale = false

    init(_ wire: LetGoOn<PrinterConnection>, authority: String?, pictures: PictureSource) {
        self.wire = wire
        self.authority = authority
        self.pictures = pictures
    }

    deinit {
        hand.finish()
    }

    public func appear(keeping file: String?) {
        name(named ?? file)
    }

    public func leave() {
        look(for: nil)
        stopReading()
    }

    public func view(_ file: String) {
        name(file)
        act { [fetch, pictures, authority, piecesRead] printer in
            let page = printer.viewer()

            if page.open == nil && page.blank?.reading == nil {
                Self.begin(printer, fetch, pictures, authority, piecesRead)
            }
        }
    }

    public func load(_ file: String) {
        name(file)
        act { [fetch, pictures, authority, piecesRead] printer in
            Self.begin(printer, fetch, pictures, authority, piecesRead)
        }
    }

    public func stopReading() {
        act { [fetch] _ in Self.callOff(fetch) }
    }

    public func goToLayer(_ layer: UInt32, done: @escaping @MainActor @Sendable () -> Void = {}) {
        act(done: done) { $0.viewerGoToLayer(layer: layer) }
    }

    public func step(_ step: PrinterViewerStep) {
        act { $0.viewerStep(step: step) }
    }

    public func follow(_ follows: Bool) {
        act { $0.viewerFollow(follows: follows) }
    }

    public func lookFrom(face: Int) {
        act { $0.viewerFace(choice: UInt32(face)) }
    }

    public func colourBy(_ choice: Int) {
        act { $0.viewerColourBy(choice: UInt32(choice)) }
    }

    public func showMoves(_ shows: Bool) {
        act { $0.viewerShowMoves(showsMoves: shows) }
    }

    public func showAlone(entry: Int) {
        act { $0.viewerShowAlone(entry: UInt32(entry)) }
    }

    public func take(finger: Int32, x: Double, y: Double) {
        hand.run { [wire] in wire.held.viewerTake(finger: finger, x: x, y: y) }
    }

    public func move(finger: Int32, x: Double, y: Double) {
        hand.run { [wire] in wire.held.viewerMove(finger: finger, x: x, y: y) }
    }

    public func letGo(finger: Int32) {
        hand.run { [wire] in wire.held.viewerLetGo(finger: finger) }
    }

    public func look(for wish: PictureWish?) {
        guard wish != self.wish else { return }

        self.wish = wish

        if let wish {
            show(wish)
        } else {
            hand.run { [self, wire] in
                wire.held.closePicture()
                onMain { [self] in frame = nil }
            }
        }
    }

    func connectionIsAnew() {
        if let wish {
            show(wish)
        }
    }

    func pageChanged() {
        act { _ in }
    }

    func pictureChanged() {
        guard !isCopying else {
            isStale = true
            return
        }

        isCopying = true
        hand.run { [self, wire] in
            let frame = wire.held.picture().flatMap(ViewerFrame.init)

            onMain { [self] in hang(frame) }
        }
    }

    func close() {
        hand.run { [fetch] in Self.callOff(fetch) }
        hand.finish()
    }

    private func hang(_ new: ViewerFrame?) {
        frame = wish == nil ? nil : new
        isCopying = false

        if isStale {
            isStale = false
            pictureChanged()
        }
    }

    private func show(_ wish: PictureWish) {
        hand.run { [wire] in try? wire.held.showPicture(area: wish.area, colours: wish.colours) }
    }

    private func name(_ file: String?) {
        let isAnother = file != named

        named = file
        act { [fetch] printer in
            if isAnother {
                Self.callOff(fetch)
            }

            try? printer.viewFile(file: file)
        }
    }

    private func act(
        done: @escaping @MainActor @Sendable () -> Void = {},
        _ work: @escaping @Sendable (PrinterConnection) -> Void
    ) {
        hand.run { [self, wire] in
            work(wire.held)

            let page = wire.held.viewer()

            onMain { [self] in
                self.page = page
                done()
            }
        }
    }

    private nonisolated static func begin(
        _ printer: PrinterConnection,
        _ fetch: Guarded<FileFetch?>,
        _ pictures: PictureSource,
        _ authority: String?,
        _ piecesRead: Guarded<Int>
    ) {
        callOff(fetch)

        guard let load = printer.loadViewedFile() else { return }

        let place = ShownAddress(address: load.address(), isAtThePrinter: true)
        let address: @Sendable () -> String? = { pictures.addressToFetch(place) }

        fetch.with {
            $0 = FileFetch(load: load, address: address, authority: authority, piecesRead: piecesRead)
        }
    }

    private nonisolated static func callOff(_ fetch: Guarded<FileFetch?>) {
        fetch.with { fetch in
            defer { fetch = nil }

            return fetch
        }?.callOff()
    }
}
