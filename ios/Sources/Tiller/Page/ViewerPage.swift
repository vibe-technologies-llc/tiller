import SwiftUI
import TillerMobile
import TillerPhone

struct ViewerPage: View {
    private static let wide: CGFloat = 560
    private static let widthOfTheControlsBeside: CGFloat = 320
    private static let shareOfThePicture = 0.55

    let line: Line

    @SceneStorage private var kept: String

    init(line: Line) {
        self.line = line
        _kept = SceneStorage(wrappedValue: "", "viewer.file.\(line.saved.id)")
    }

    var body: some View {
        let viewing = line.viewing

        Group {
            if let page = viewing.page, let open = page.open {
                opened(page, open)
            } else if let blank = viewing.page?.blank {
                NothingOpen(blank: blank, viewing: viewing)
            } else {
                Color.clear
            }
        }
        .onAppear { viewing.appear(keeping: kept.isEmpty ? nil : kept) }
        .onDisappear { viewing.leave() }
        .onChange(of: viewing.named) { kept = viewing.named ?? "" }
    }

    private func opened(_ page: ShownViewerPage, _ open: ShownOpenFile) -> some View {
        GeometryReader { room in
            let isBeside = room.size.width > room.size.height && room.size.width >= Self.wide
            let layout = isBeside ? AnyLayout(HStackLayout(spacing: 0)) : AnyLayout(VStackLayout(spacing: 0))

            layout {
                ViewerPicture(viewing: line.viewing, spoken: open.spoken)
                    .frame(
                        maxWidth: .infinity,
                        maxHeight: isBeside ? .infinity : room.size.height * Self.shareOfThePicture
                    )

                ScrollView {
                    ViewerControls(page: page, open: open, viewing: line.viewing)
                        .padding(16)
                }
                .frame(width: isBeside ? Self.widthOfTheControlsBeside : nil)
                .frame(maxWidth: isBeside ? nil : .infinity, maxHeight: .infinity)
            }
        }
    }
}

private struct NothingOpen: View {
    let blank: ShownViewerBlank
    let viewing: Viewing

    var body: some View {
        ScrollView {
            Empty(glyph: .viewer, title: blank.title, words: blank.words) {
                if let reading = blank.reading {
                    ProgressView(value: reading.fraction).accessibilityHidden(true)
                    Quiet(reading.words)
                    PressButton(label: reading.stopLabel, onPress: viewing.stopReading)
                }

                if let offer = blank.load {
                    ViewerOfferButton(offer: offer, look: .primary, viewing: viewing)
                }
            }
        }
    }
}

struct ViewerOfferButton: View {
    let offer: ShownViewerOffer
    var look = ButtonLook.plain
    let viewing: Viewing

    var body: some View {
        PressButton(label: offer.label, look: look, refused: offer.refused) {
            if offer.refused == nil {
                viewing.load(offer.path)
            }
        }

        if let refused = offer.refused {
            Quiet(refused)
        }
    }
}
