import AVFoundation
import SwiftUI
import TillerMobile
import TillerPhone

struct FilmPlayer: View {
    let film: ShownFilm
    let line: Line

    @Environment(\.openURL) private var openURL

    var body: some View {
        if line.showing.signIn.signedInWords != nil {
            FetchedReel(film: film, line: line)
        } else if let address {
            if line.saved.authority == nil {
                Reel(address: address) { openInTheBrowser(address) }
                    .id(address)
            } else {
                Quiet(
                    """
                    This app cannot play videos from a printer with a certificate authority of its own. \
                    The browser plays it if this phone trusts that authority.
                    """
                )
                PressButton(label: "Open it in the browser", fillsItsRoom: true) { openInTheBrowser(address) }
            }
        }
    }

    private var address: URL? {
        URL(string: line.printer.urlOf(place: ShownAddress(address: film.fetch, isAtThePrinter: true)))
    }

    private func openInTheBrowser(_ address: URL) {
        openURL(address)
    }
}

private struct FetchedReel: View {
    let film: ShownFilm
    let line: Line

    @Environment(\.openURL) private var openURL
    @State private var file: URL?
    @State private var hasFailed = false

    var body: some View {
        Group {
            if let file {
                Reel(address: file, onOpen: openTheWebsite)
            } else if hasFailed {
                Quiet("The video did not come.")
                PressButton(label: "Open it in the browser", fillsItsRoom: true, onPress: openTheWebsite)
            } else {
                Quiet("Fetching the video…")
            }
        }
        .task(id: film.fetch) { await fetch() }
        .onDisappear(perform: throwAway)
    }

    private func throwAway() {
        file.map { try? FileManager.default.removeItem(at: $0) }
        file = nil
    }

    private func fetch() async {
        let wanted = FileManager.default.temporaryDirectory.appendingPathComponent("tiller-film-\(UUID().uuidString).mp4")
        let place = ShownAddress(address: film.fetch, isAtThePrinter: true)

        hasFailed = false
        throwAway()

        if await line.pictures.keep(place, in: wanted) {
            file = wanted
        } else {
            hasFailed = true
        }
    }

    private func openTheWebsite() {
        if let website = URL(string: line.printer.urlOf(place: ShownAddress(address: "/", isAtThePrinter: true))) {
            openURL(website)
        }
    }
}

private struct Reel: View {
    private static let widthToHeight: CGFloat = 16.0 / 9.0
    private static let betweenLooks: Duration = .milliseconds(250)

    let onOpen: () -> Void

    @Environment(\.scenePhase) private var phase
    @State private var player: AVPlayer
    @State private var isPlaying = false
    @State private var hasFailed = false

    init(address: URL, onOpen: @escaping () -> Void) {
        let player = AVPlayer(url: address)

        player.isMuted = true
        self.onOpen = onOpen
        _player = State(initialValue: player)
    }

    var body: some View {
        if hasFailed {
            Quiet("This phone cannot play it.")
            PressButton(label: "Open it in the browser", fillsItsRoom: true, onPress: onOpen)
        } else {
            Screen(player: player)
                .aspectRatio(Self.widthToHeight, contentMode: .fit)
                .accessibilityLabel("The video")
                .onAppear { player.play() }
                .onDisappear { player.pause() }
                .onChange(of: phase) {
                    if phase != .active {
                        player.pause()
                    }
                }
                .task { await watch() }

            Beside {
                PressButton(label: isPlaying ? "Pause" : "Play", fillsItsRoom: true, onPress: playOrPause)
                PressButton(label: "From the start", fillsItsRoom: true, onPress: startOver)
            }
        }
    }

    private func watch() async {
        while !Task.isCancelled {
            isPlaying = player.timeControlStatus != .paused
            hasFailed = player.currentItem?.status == .failed

            try? await Task.sleep(for: Self.betweenLooks)
        }
    }

    private func playOrPause() {
        if isPlaying {
            player.pause()
        } else if let item = player.currentItem, item.currentTime() >= item.duration {
            startOver()
        } else {
            player.play()
        }
    }

    private func startOver() {
        player.seek(to: .zero)
        player.play()
    }
}

private struct Screen: UIViewRepresentable {
    let player: AVPlayer

    func makeUIView(context: Context) -> Film {
        let view = Film()

        view.show(player)

        return view
    }

    func updateUIView(_ view: Film, context: Context) {
        view.show(player)
    }

    final class Film: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }

        func show(_ player: AVPlayer) {
            let layer = layer as? AVPlayerLayer

            layer?.player = player
            layer?.videoGravity = .resizeAspect
        }
    }
}
