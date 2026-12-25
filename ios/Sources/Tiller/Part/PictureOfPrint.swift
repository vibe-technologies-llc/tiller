import SwiftUI
import TillerPhone

struct PictureOfPrint: View {
    let path: String?
    let source: PictureSource
    let side: CGFloat
    var isFolder = false

    @Environment(\.paint) private var paint
    @State private var picture: UIImage?

    var body: some View {
        ZStack {
            paint.ground

            if let picture {
                Image(uiImage: picture).resizable().scaledToFit()
            } else {
                GlyphView(isFolder ? .files : .file).foregroundStyle(paint.muted)
            }
        }
        .frame(width: side, height: side)
        .clipShape(.rect(cornerRadius: 6))
        .accessibilityHidden(true)
        .task(id: path) { await look() }
    }

    private func look() async {
        picture = path.flatMap { Pictures.shared.alreadyHere($0, from: source) }

        if let path, picture == nil {
            picture = await Pictures.shared.atThePrinter(path, from: source)
        }
    }
}
