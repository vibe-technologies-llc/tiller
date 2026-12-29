import Foundation
import TillerMobile

public typealias CameraMaking<Picture> = @Sendable (CameraBits, _ largestSide: Int) -> Picture?

final class CameraRun: Sendable {
    let side: Guarded<Int>
    let watch = Guarded<PrinterCameraWatch?>(nil)
    let isOver = Guarded(false)

    init(side: Int) {
        self.side = Guarded(side)
    }
}

private final class Telling: PrinterCameraListener {
    private let tell: @Sendable () -> Void

    init(_ tell: @escaping @Sendable () -> Void) {
        self.tell = tell
    }

    func newer() {
        tell()
    }
}

final class CameraRig<Picture: Sendable>: Sendable {
    typealias Heard = @Sendable (CameraRun, Picture?, ShownCameraWatch) -> Void

    private let wire: LetGoOn<PrinterConnection>
    private let camera: String
    private let limits: PictureLimits
    private let make: CameraMaking<Picture>
    private let hand = Guarded<Hand?>(nil)
    private let run = Guarded<CameraRun?>(nil)

    init(
        _ wire: LetGoOn<PrinterConnection>,
        camera: String,
        limits: PictureLimits,
        make: @escaping CameraMaking<Picture>
    ) {
        self.wire = wire
        self.camera = camera
        self.limits = limits
        self.make = make
    }

    deinit {
        rest()
        hand.with { $0?.finish() }
    }

    func isCurrent(_ other: CameraRun) -> Bool {
        run.with { $0 === other }
    }

    func watch(sidesOf side: Int, heard: @escaping Heard) {
        if let running = run.with({ $0 }) {
            resize(running, to: side, heard: heard)
        } else {
            begin(sidesOf: side, heard: heard)
        }
    }

    func rest() {
        let old = run.with { run in
            defer { run = nil }

            return run
        }

        guard let old else { return }

        old.isOver.with { $0 = true }
        onHand {
            let watch = old.watch.with { watch in
                defer { watch = nil }

                return watch
            }

            watch?.stop()
        }
    }

    func developed(_ data: Data, sidesOf side: Int) async -> Picture? {
        await withCheckedContinuation { made in
            let isTaken = onHand { [limits, make] in
                made.resume(returning: Self.develop(.jpeg(bytes: data), side, limits, make))
            }

            if !isTaken {
                made.resume(returning: nil)
            }
        }
    }

    static func develop(
        _ picture: ShownCameraPicture,
        _ side: Int,
        _ limits: PictureLimits,
        _ make: CameraMaking<Picture>
    ) -> Picture? {
        CameraBits(picture, within: limits).flatMap { make($0, side) }
    }

    private func begin(sidesOf side: Int, heard: @escaping Heard) {
        let new = CameraRun(side: side)
        let hand = theHand()

        run.with { $0 = new }

        hand.run { [wire, camera, limits, make, weak new] in
            guard let new else { return }

            let telling = Telling { [weak new] in
                hand.run { [weak new] in
                    if let new {
                        Self.read(new, limits, make, heard)
                    }
                }
            }
            let watch = wire.held.watchCamera(id: camera, listener: telling)

            new.watch.with { $0 = watch }
            Self.start(watch, sidesOf: side, of: new, heard: heard)
        }
    }

    private func resize(_ running: CameraRun, to side: Int, heard: @escaping Heard) {
        let isNew = running.side.with { old in
            defer { old = side }

            return old != side
        }

        if isNew {
            onHand {
                if let watch = running.watch.with({ $0 }) {
                    Self.start(watch, sidesOf: side, of: running, heard: heard)
                }
            }
        }
    }

    private static func start(_ watch: PrinterCameraWatch, sidesOf side: Int, of run: CameraRun, heard: Heard) {
        do {
            try watch.start(largestSide: UInt32(clamping: side))
        } catch {
            heard(run, nil, ShownCameraWatch(words: wordsOf(error), trouble: nil, takesStills: true, showsPicture: false))
        }
    }

    private static func read(_ run: CameraRun, _ limits: PictureLimits, _ make: CameraMaking<Picture>, _ heard: Heard) {
        guard !run.isOver.with({ $0 }), let watch = run.watch.with({ $0 }) else { return }

        let picture = watch.picture()
        let state = watch.state()
        let made = picture.flatMap { develop($0, run.side.with { $0 }, limits, make) }

        heard(run, made, state)
    }

    private func theHand() -> Hand {
        hand.with { hand in
            let kept = hand ?? Hand("watching")

            hand = kept

            return kept
        }
    }

    @discardableResult
    private func onHand(_ work: @escaping Hand.Work) -> Bool {
        theHand().run(work)
    }
}
