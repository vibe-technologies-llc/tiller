import SwiftUI
import TillerMobile
import TillerPhone

struct ViewerPicture: View {
    let viewing: Viewing
    let spoken: String

    @Environment(\.paint) private var paint
    @Environment(\.displayScale) private var scale
    @Environment(\.scenePhase) private var phase

    var body: some View {
        GeometryReader { room in
            let wish =
                phase == .background
                ? nil
                : PictureWish(
                    width: room.size.width,
                    height: room.size.height,
                    scale: scale,
                    colours: paint.viewerColours
                )

            ZStack {
                paint.panel

                if let frame = viewing.frame {
                    Image(decorative: frame.image, scale: 1)
                        .resizable()
                        .aspectRatio(contentMode: .fit)
                }

                Fingers(viewing: viewing, density: wish?.area.density ?? 1)
            }
            .onChange(of: wish, initial: true) { viewing.look(for: wish) }
        }
        .clipped()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken)
        .accessibilityAddTraits(.isImage)
    }
}
