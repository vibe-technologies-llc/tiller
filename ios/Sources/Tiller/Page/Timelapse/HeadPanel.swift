import SwiftUI
import TillerMobile
import TillerPhone

struct HeadPanel: View {
    let head: ShownTimelapseHead
    let line: Line

    var body: some View {
        Panel(title: "Time-lapse") {
            StateWords(words: head.headline, tone: head.tone)
            Text(head.words)

            if let trouble = head.trouble {
                Quiet(trouble)
            }

            if let rendering = head.rendering {
                Quiet(rendering.words)

                if let fraction = rendering.fraction {
                    ProgressView(value: min(max(fraction, 0), 1)).accessibilityLabel("Making the video")
                }
            }

            LastPicture(path: head.picture, source: line.pictures, caption: head.caption)
            Facts(facts: head.facts)
            Deeds(buttons: head.buttons, presses: line.presses)
        }
    }
}

private struct LastPicture: View {
    let path: String?
    let source: PictureSource
    let caption: String

    @State private var picture: UIImage?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let picture {
                Image(uiImage: picture)
                    .resizable()
                    .scaledToFit()
                    .clipShape(.rect(cornerRadius: 6))
                    .accessibilityLabel(caption)
            }

            Quiet(caption)
        }
        .task(id: path) { await look() }
    }

    private func look() async {
        guard let path else {
            picture = nil
            return
        }

        if let found = await Pictures.shared.atThePrinter(path, from: source) {
            picture = found
        }
    }
}
