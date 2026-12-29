import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

private let aWhile = Duration.milliseconds(400)

private final class Maker: Sendable {
    struct Made {
        let number: Int
        let side: Int
        let isOnMain: Bool
    }

    let calls = Guarded<[Made]>([])
    let isHeld = Guarded(false)

    private let gate = DispatchSemaphore(value: 0)

    var make: CameraMaking<Int> {
        { [self] bits, side in
            guard case .encoded(let data) = bits else { return nil }

            let number = PretendCamera.number(of: data)

            calls.with { $0.append(Made(number: number, side: side, isOnMain: Thread.isMainThread)) }

            if isHeld.with({ $0 }) {
                gate.wait()
            }

            return number
        }
    }

    var count: Int {
        calls.with { $0.count }
    }

    func release() {
        isHeld.with { $0 = false }
        gate.signal()
    }
}

@MainActor
private struct Shed {
    let bench: Bench
    let pretend: PretendCamera
    let relay: Relay
    let desk: Desk
    let line: Line
    let camera: ShownCameraCard
    let maker = Maker()

    init(streams: Bool = true) async throws {
        let bench = try await Bench()
        let pretend = try PretendCamera(streams: streams)
        let relay = try Relay(to: bench.address)

        try await Self.addACamera(pretend, to: bench)

        let desk = Desk(folder: bench.folder.appendingPathComponent("phone"), credentials: MemoryCredentialStore())

        desk.comesToTheFront()
        desk.add(name: "Shed", address: relay.address, authority: nil)

        try await until("a printer that is ready") { desk.line?.showing.standing.headline == "Ready" }

        let line = try #require(desk.line)

        line.ask { $0.readCameras() }

        try await until("the camera", seen: { "\(line.showing.cameras)" }) { !line.showing.cameras.cameras.isEmpty }

        self.bench = bench
        self.pretend = pretend
        self.relay = relay
        self.desk = desk
        self.line = line
        camera = try #require(line.showing.cameras.cameras.first)
    }

    func watching() -> Watching<Int> {
        Watching(line, camera: camera.id, make: maker.make)
    }

    func sight(
        inSight: Bool = true,
        inFront: Bool = true,
        isOn: Bool = true,
        side: Int = 640
    ) -> CameraSight {
        CameraSight(isInSight: inSight, isInFront: inFront, isOn: isOn, largestSide: side, still: camera.still)
    }

    var seen: PretendCamera.Seen {
        pretend.seen.with { $0 }
    }

    func pictures(_ watching: Watching<Int>, _ what: String, after: Int = 0) async throws -> Int {
        try await until(what, seen: { "\(String(describing: watching.state)) \(seen)" }) {
            (watching.picture ?? 0) > after
        }

        return try #require(watching.picture)
    }

    func untilNobodyWatches() async throws {
        try await until("the stream closed", seen: { "\(seen)" }) { seen.streamsOpen == 0 }
    }

    func end() {
        relay.end()
        pretend.end()
        bench.end()
    }

    private static func addACamera(_ pretend: PretendCamera, to bench: Bench) async throws {
        let url = try #require(URL(string: "http://\(bench.address)/server/webcams/item"))
        var request = URLRequest(url: url)

        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONSerialization.data(withJSONObject: [
            "name": "Door", "service": "mjpegstreamer", "stream_url": pretend.stream, "snapshot_url": pretend.still,
        ])

        let (_, response) = try await URLSession.shared.data(for: request)

        #expect((response as? HTTPURLResponse)?.statusCode == 200)
    }
}

enum Leaving: CaseIterable {
    case outOfSight, inTheBack, switchedOff
}

@MainActor
struct CameraTests {
    @Test func `pictures arrive newer each time, made off the main thread, and no still is asked for`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        watching.look(for: shed.sight())

        var newest = 0

        for _ in 0..<5 {
            newest = try await shed.pictures(watching, "a newer picture", after: newest)
        }

        #expect(watching.state?.showsPicture == true)
        #expect(!watching.takesStills)
        #expect(shed.seen.stillsAsked == 0)
        #expect(shed.maker.calls.with { $0.allSatisfy { !$0.isOnMain && $0.side == 640 } })

        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test(arguments: Leaving.allCases)
    func `a camera that is not seen is asked nothing and moves again when seen`(leaving: Leaving) async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        watching.look(for: shed.sight())
        _ = try await shed.pictures(watching, "a picture")

        watching.look(
            for: shed.sight(
                inSight: leaving != .outOfSight,
                inFront: leaving != .inTheBack,
                isOn: leaving != .switchedOff
            )
        )

        #expect(watching.picture == nil)
        #expect(watching.state == nil)

        try await shed.untilNobodyWatches()

        let before = shed.seen

        try await Task.sleep(for: aWhile)

        #expect(shed.seen.streamsAsked == before.streamsAsked)
        #expect(shed.seen.stillsAsked == 0)
        #expect(watching.picture == nil)

        watching.look(for: shed.sight())
        _ = try await shed.pictures(watching, "a picture again", after: before.framesSent)

        #expect(shed.seen.streamsAsked == before.streamsAsked + 1)

        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test func `a camera that never was in sight or has no size is not asked`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        watching.look(for: shed.sight(side: 0))
        watching.look(for: shed.sight(inSight: false))

        try await Task.sleep(for: aWhile)

        #expect(shed.seen.streamsAsked == 0)
        #expect(shed.seen.stillsAsked == 0)
    }

    @Test func `a new side reaches the maker over the same stream`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        watching.look(for: shed.sight(side: 640))
        _ = try await shed.pictures(watching, "a picture")

        watching.look(for: shed.sight(side: 320))

        try await until("a picture of the new side") { shed.maker.calls.with { $0.last?.side == 320 } }

        #expect(watching.picture != nil)
        #expect(shed.seen.streamsAsked == 1)

        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test func `starting again and again leaves one stream at most`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        for _ in 0..<20 {
            watching.look(for: shed.sight())
            watching.leave()
        }

        watching.look(for: shed.sight())
        _ = try await shed.pictures(watching, "a picture")

        try await until("one stream", seen: { "\(shed.seen)" }) { shed.seen.streamsOpen == 1 }
        try await Task.sleep(for: aWhile)

        #expect(shed.seen.streamsOpen == 1)

        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test func `a watching that is let go ends its stream`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        var watching: Watching<Int>? = shed.watching()

        watching?.look(for: shed.sight())
        _ = try await shed.pictures(try #require(watching), "a picture")

        watching = nil

        try await shed.untilNobodyWatches()
    }

    @Test func `after the link was lost and is back it moves again`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        watching.look(for: shed.sight())
        _ = try await shed.pictures(watching, "a picture")

        shed.relay.cut()

        try await until("no picture without a link", seen: { "\(String(describing: watching.state))" }) {
            watching.picture == nil
        }
        try await shed.untilNobodyWatches()

        let sent = shed.seen.framesSent

        shed.relay.mend()
        shed.line.lookNow()

        _ = try await shed.pictures(watching, "a picture after the link came back", after: sent)

        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test func `a stream that never comes gives way to stills, fetched only then and only while seen`() async throws {
        let shed = try await Shed(streams: false)

        defer { shed.end() }

        let watching = shed.watching()

        #expect(shed.seen.stillsAsked == 0)

        watching.look(for: shed.sight())

        try await until("stills wanted", seen: { "\(shed.seen)" }) { watching.takesStills }

        #expect(shed.seen.streamsAsked > 0)

        let first = try await shed.pictures(watching, "a still", after: PretendCamera.firstStill)
        _ = try await shed.pictures(watching, "a newer still", after: first)

        watching.look(for: shed.sight(inSight: false))

        #expect(watching.picture == nil)

        try await Task.sleep(for: aWhile)

        let asked = shed.seen.stillsAsked

        try await Task.sleep(for: .seconds(2))

        #expect(shed.seen.stillsAsked == asked)
        #expect(watching.picture == nil)
    }

    @Test func `a slow maker gets the newest picture and never a queue of them`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        shed.maker.isHeld.with { $0 = true }
        watching.look(for: shed.sight())

        try await until("the maker at work") { shed.maker.count == 1 }

        let sent = shed.seen.framesSent

        try await until("many pictures sent meanwhile") { shed.seen.framesSent > sent + 60 }

        #expect(shed.maker.count == 1)

        let atRelease = shed.seen.framesSent

        shed.maker.release()

        try await until("the next picture") { shed.maker.count >= 2 }

        #expect(shed.maker.calls.with { $0[1].number } > atRelease - 30)

        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test func `leaving the printer in the middle of a picture ends without a crash or a hang`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        var watching: Watching<Int>? = shed.watching()

        shed.maker.isHeld.with { $0 = true }
        watching?.look(for: shed.sight())

        try await until("the maker at work") { shed.maker.count == 1 }

        shed.desk.remove(shed.line.saved)

        #expect(shed.desk.line == nil)

        watching?.leave()
        watching = nil
        shed.maker.release()

        try await shed.untilNobodyWatches()
        try await Task.sleep(for: aWhile)

        #expect(shed.maker.count == 1)
    }

    @Test func `the stop goes out while a picture is being made slowly`() async throws {
        let shed = try await Shed()

        defer { shed.end() }

        let watching = shed.watching()

        shed.maker.isHeld.with { $0 = true }
        watching.look(for: shed.sight())

        try await until("the maker at work") { shed.maker.count == 1 }

        shed.line.stop()

        try await until("the stop") { shed.line.showing.standing.headline == "Klipper has shut down" }

        #expect(shed.maker.isHeld.with { $0 })
        #expect(shed.maker.count == 1)

        shed.maker.release()
        watching.leave()
        try await shed.untilNobodyWatches()
    }

    @Test func `a picture whose bytes do not fit its measures is not built`() {
        let limits = PictureLimits(bytes: 16, longestSide: 100)
        let built = Guarded(0)
        let make: CameraMaking<Int> = { _, _ in
            built.with { $0 += 1 }

            return 1
        }
        let wrong: [ShownCameraPicture] = [
            .pixels(width: 2, height: 2, rgba: Data(count: 15)),
            .pixels(width: 2, height: 2, rgba: Data(count: 17)),
            .pixels(width: 0, height: 2, rgba: Data()),
            .pixels(width: 2, height: 0, rgba: Data()),
            .pixels(width: .max, height: .max, rgba: Data(count: 4)),
            .jpeg(bytes: Data()),
            .jpeg(bytes: Data(count: 17)),
        ]

        for picture in wrong {
            #expect(CameraRig<Int>.develop(picture, 640, limits, make) == nil, "\(picture)")
        }

        #expect(built.with { $0 } == 0)
        #expect(CameraRig<Int>.develop(.pixels(width: 2, height: 2, rgba: Data(count: 16)), 640, limits, make) == 1)
        #expect(CameraRig<Int>.develop(.jpeg(bytes: Data(count: 16)), 640, limits, make) == 1)
        #expect(built.with { $0 } == 2)
    }

    @Test func `the browser is offered only where the watch does not play the camera`() {
        let unseen = card(.unseen(words: "No player.", link: "http://camera.local/"), trouble: "Old trouble.")
        let playing = ShownCameraWatch(words: "Getting the picture", trouble: nil, takesStills: false, showsPicture: false)
        let refusing = ShownCameraWatch(words: "No player.", trouble: nil, takesStills: false, showsPicture: false)
        let troubled = ShownCameraWatch(words: "", trouble: "New trouble.", takesStills: true, showsPicture: false)
        let off = card(.unseen(words: "No player.", link: "http://camera.local/"), trouble: nil, isOn: false)

        let offered = CameraWords(words: "No player.", link: "http://camera.local/")

        #expect(Watching<Int>.words(for: unseen, watched: playing) == CameraWords(words: "Old trouble.", link: nil))
        #expect(Watching<Int>.words(for: unseen, watched: refusing) == offered)
        #expect(Watching<Int>.words(for: unseen, watched: troubled) == CameraWords(words: "New trouble.", link: nil))
        #expect(Watching<Int>.words(for: unseen, watched: nil) == CameraWords(words: "Old trouble.", link: nil))
        #expect(Watching<Int>.words(for: off, watched: nil) == offered)
    }

    private func card(_ feed: ShownCameraFeed, trouble: String?, isOn: Bool = true) -> ShownCameraCard {
        ShownCameraCard(
            id: "door", name: "Door", isOn: isOn, state: "On", tone: .good, trouble: trouble, width: 4, height: 3,
            rotationDegrees: 0, isMirroredAcross: false, isMirroredDown: false, feed: feed, still: nil,
            snapshot: nil, switch: nil, remove: nil, spoken: "Door camera"
        )
    }
}
