import SwiftUI
import TillerMobile
import TillerPhone

struct LightsPage: View {
    let line: Line

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if let blank = line.showing.lights.blank {
                    Panel(title: blank.title) { Quiet(blank.words) }
                }
                ForEach(line.showing.lights.strips, id: \.id) { strip in
                    Panel(title: strip.name) {
                        Quiet(strip.about)
                        strip.picture.map { Quiet($0.words) }
                        Text(strip.says)
                        ForEach(strip.troubles, id: \.self) { Quiet($0) }
                        PressButton(label: strip.switch.label, refused: strip.switch.refused) { line.presses.press(strip.switch.action) }
                        if let follow = strip.follow { PressButton(label: follow.label, refused: follow.refused) { line.presses.press(follow.action) } }
                    }
                }
            }
            .padding(16)
        }
        .onAppear { line.readTheLights() }
    }
}
