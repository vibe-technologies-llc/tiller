import SwiftUI
import TillerMobile
import TillerPhone

struct CameraPicture: View {
    let camera: ShownCameraCard
    let line: Line

    @Environment(\.paint) private var paint
    @Environment(\.scenePhase) private var phase
    @State private var picture: UIImage?

    var body: some View {
        let watching = Watching(
            still: camera.isOn && phase != .background ? camera.still : nil,
            turn: camera.turn
        )

        ZStack {
            paint.ground

            if let picture {
                Image(uiImage: picture).resizable().scaledToFit().accessibilityLabel(camera.spoken)
            } else {
                NoPicture(camera: camera)
            }
        }
        .aspectRatio(picture == nil ? nil : camera.widthToHeight, contentMode: .fit)
        .frame(maxWidth: .infinity)
        .clipShape(.rect(cornerRadius: 6))
        .task(id: watching) { await watch(watching) }
    }

    private func watch(_ watching: Watching) async {
        guard let still = watching.still else {
            picture = nil
            return
        }

        while !Task.isCancelled {
            picture = await Tiller.picture(at: still.address, from: line.pictures, turned: watching.turn)

            try? await Task.sleep(for: .milliseconds(still.everyMilliseconds))
        }
    }
}

private struct Watching: Equatable {
    let still: ShownStill?
    let turn: PictureTurn
}

private struct NoPicture: View {
    let camera: ShownCameraCard

    @Environment(\.openURL) private var openURL

    var body: some View {
        Empty(
            glyph: .cameras,
            title: camera.isOn ? "No picture yet" : camera.state,
            words: unseen?.words ?? camera.trouble ?? ""
        ) {
            if let link = unseen?.link.flatMap(URL.init(string:)) {
                PressButton(label: "Open it in the browser") { openURL(link) }
            }
        }
    }

    private var unseen: (words: String, link: String?)? {
        if case .unseen(let words, let link) = camera.feed {
            (words, link)
        } else {
            nil
        }
    }
}
