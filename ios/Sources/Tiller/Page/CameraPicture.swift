import SwiftUI
import TillerMobile
import TillerPhone

struct WatchedCamera<Content: View>: View {
    let camera: ShownCameraCard
    let line: Line

    @ViewBuilder let content: (Watching<CGImage>) -> Content

    var body: some View {
        Watcher(camera: camera, line: line, content: content)
            .id(Watched(line: ObjectIdentifier(line), camera: camera.id))
    }
}

private struct Watched: Hashable {
    let line: ObjectIdentifier
    let camera: String
}

private struct Watcher<Content: View>: View {
    let content: (Watching<CGImage>) -> Content

    @State private var watching: Watching<CGImage>

    init(camera: ShownCameraCard, line: Line, content: @escaping (Watching<CGImage>) -> Content) {
        self.content = content
        _watching = State(
            initialValue: Watching(line, camera: camera.id, make: cameraPictures(within: line.pictures.limits))
        )
    }

    var body: some View {
        content(watching)
    }
}

struct CameraPicture: View {
    let camera: ShownCameraCard
    let watching: Watching<CGImage>

    @Environment(\.paint) private var paint
    @Environment(\.displayScale) private var scale
    @Environment(\.scenePhase) private var phase
    @State private var isHere = false
    @State private var room = Room()

    var body: some View {
        let sight = CameraSight(
            isInSight: isHere && room.isInSight,
            isInFront: phase != .background,
            isOn: camera.isOn,
            largestSide: Int((room.width * max(1, 1 / camera.widthToHeight) * scale).rounded(.up)),
            still: camera.still
        )

        ZStack {
            paint.ground

            if let picture = watching.picture {
                Color.clear
                    .aspectRatio(camera.widthToHeight, contentMode: .fit)
                    .overlay {
                        Image(
                            picture,
                            scale: 1,
                            orientation: Image.Orientation(camera.turn),
                            label: Text(camera.spoken)
                        )
                        .resizable()
                        .scaledToFit()
                    }
            } else {
                Color.clear.aspectRatio(camera.widthToHeight, contentMode: .fit)
                NoPicture(camera: camera, words: watching.words(for: camera))
            }
        }
        .frame(maxWidth: .infinity)
        .clipShape(.rect(cornerRadius: 6))
        .onGeometryChange(for: Room.self) { proxy in
            let shown = proxy.bounds(of: .scrollView(axis: .vertical))
            let whole = CGRect(origin: .zero, size: proxy.size)

            return Room(width: proxy.size.width, isInSight: shown.map { $0.intersects(whole) } ?? true)
        } action: {
            room = $0
        }
        .onAppear {
            isHere = true
            watching.look(for: sight)
        }
        .onDisappear {
            isHere = false
            watching.leave()
        }
        .onChange(of: sight, initial: true) { watching.look(for: sight) }
    }
}

private struct Room: Equatable {
    var width: CGFloat = 0
    var isInSight = false
}

private struct NoPicture: View {
    let camera: ShownCameraCard
    let words: CameraWords

    @Environment(\.openURL) private var openURL

    var body: some View {
        Empty(glyph: .cameras, title: camera.isOn ? "No picture yet" : camera.state, words: words.words) {
            if let link = words.link.flatMap(URL.init(string:)) {
                PressButton(label: "Open it in the browser") { openURL(link) }
            }
        }
    }
}

extension Image.Orientation {
    fileprivate init(_ turn: PictureTurn) {
        self =
            switch turn {
            case .upright: .up
            case .mirrored: .upMirrored
            case .upsideDown: .down
            case .upsideDownMirrored: .downMirrored
            case .leftMirrored: .leftMirrored
            case .right: .right
            case .rightMirrored: .rightMirrored
            case .left: .left
            }
    }
}
