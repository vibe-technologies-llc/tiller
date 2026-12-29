import Foundation
import Observation
import TillerMobile

@MainActor
@Observable
public final class Watching<Picture: Sendable> {
    public private(set) var picture: Picture?
    public private(set) var state: ShownCameraWatch?

    @ObservationIgnored private let rig: CameraRig<Picture>
    @ObservationIgnored private let pictures: PictureSource
    @ObservationIgnored private var sight = CameraSight.away
    @ObservationIgnored private var asked: ShownStill?
    @ObservationIgnored private var stills: Task<Void, Never>?
    @ObservationIgnored private var isMoving = false

    public init(_ line: Line, camera: String, make: @escaping CameraMaking<Picture>) {
        rig = CameraRig(line.wire, camera: camera, limits: line.pictures.limits, make: make)
        pictures = line.pictures
    }

    deinit {
        stills?.cancel()
    }

    public var takesStills: Bool {
        state?.takesStills == true
    }

    public func trouble(of camera: ShownCameraCard) -> String? {
        state?.trouble ?? camera.trouble
    }

    public func words(for camera: ShownCameraCard) -> CameraWords {
        Self.words(for: camera, watched: state)
    }

    static func words(for camera: ShownCameraCard, watched state: ShownCameraWatch?) -> CameraWords {
        if case .unseen(let words, let link) = camera.feed, state.map({ $0.words == words }) ?? !camera.isOn {
            return CameraWords(words: words, link: link)
        }

        return CameraWords(words: state?.trouble ?? camera.trouble ?? state?.words ?? "", link: nil)
    }

    public func leave() {
        look(for: .away)
    }

    public func look(for sight: CameraSight) {
        guard sight != self.sight else { return }

        self.sight = sight

        if sight.isWatched {
            rig.watch(sidesOf: sight.largestSide) { [weak self] run, picture, state in
                onMain { self?.hear(picture, state, from: run) }
            }
        } else {
            rig.rest()
            state = nil
            picture = nil
            isMoving = false
        }

        askForStills()
    }

    private func hear(_ made: Picture?, _ state: ShownCameraWatch, from run: CameraRun) {
        guard rig.isCurrent(run) else { return }

        if self.state != state {
            self.state = state
        }

        if let made {
            picture = made
            isMoving = true
        } else if isMoving && !state.showsPicture {
            picture = nil
            isMoving = false
        }

        askForStills()
    }

    private func askForStills() {
        let still = sight.isWatched && takesStills ? sight.still : nil

        guard still != asked else { return }

        asked = still
        stills?.cancel()
        stills = nil

        guard let still else {
            if !isMoving {
                picture = nil
            }

            return
        }

        isMoving = false
        stills = Task { [weak self, pictures] in
            while !Task.isCancelled {
                let data = await pictures.bytes(of: still.address)

                guard await self?.hang(data) == true else { return }

                try? await Task.sleep(for: .milliseconds(still.everyMilliseconds))
            }
        }
    }

    private func hang(_ data: Data?) async -> Bool {
        var made: Picture?

        if let data {
            made = await rig.developed(data, sidesOf: sight.largestSide)
        }

        guard !Task.isCancelled else { return false }

        picture = made

        return true
    }
}
