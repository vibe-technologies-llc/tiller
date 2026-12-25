import SwiftUI
import TillerMobile
import TillerPhone

struct Banner: View {
    let line: Line
    let mostHeight: CGFloat

    @Environment(\.paint) private var paint

    var body: some View {
        if let banner = line.showing.standing.banner {
            AsTallAsItsContent(mostHeight: mostHeight) {
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 10) {
                        GlyphView(Glyph(ofTrouble: banner.icon)).foregroundStyle(paint.of(banner.tone))
                        Text(banner.headline).font(.heading)
                    }
                    .accessibilityElement(children: .combine)

                    if let words = banner.klippersWords {
                        Text(words)
                    }

                    ForEach([banner.explanation, banner.age].compactMap(\.self), id: \.self) { Quiet($0) }

                    Remedies(line: line, banner: banner)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .background(paint.raised)
            .onChange(of: banner.headline, initial: true) {
                AccessibilityNotification.Announcement(banner.headline).post()
            }
        }
    }
}

private struct Remedies: View {
    let line: Line
    let banner: ShownBanner

    @Environment(\.openURL) private var openURL

    var body: some View {
        if banner.tryNow != nil {
            Quiet("At home, iOS has to let tiller into your network: Settings, Privacy & Security, Local Network.")
        }

        Flow {
            ForEach(banner.remedies, id: \.label) { ActionButton(button: $0, presses: line.presses) }

            if let tryNow = banner.tryNow {
                PressButton(label: tryNow.label, refused: tryNow.refused, onPress: line.lookNow)
                PressButton(label: "Open Settings", look: .bare, onPress: openTheSettingsOfTheApp)
            }

            if let same = banner.samePrinter {
                PressButton(label: same.label) { line.ask { $0.itIsTheSamePrinter() } }
            }
        }
    }

    private func openTheSettingsOfTheApp() {
        if let settings = URL(string: UIApplication.openSettingsURLString) {
            openURL(settings)
        }
    }
}
