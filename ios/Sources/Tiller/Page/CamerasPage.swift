import SwiftUI
import TillerMobile
import TillerPhone

struct CamerasPage: View {
    let line: Line

    var body: some View {
        let cameras = line.showing.cameras
        let offered = cameras.offered + [cameras.testPicture].compactMap(\.self)

        ScrollView {
            if let blank = cameras.blank {
                Empty(glyph: .cameras, title: blank.title, words: blank.words) {
                    if blank.canTryAgain {
                        PressButton(label: "Try again") { line.ask { $0.readCamerasAgain() } }
                    }
                }
            }

            LazyVGrid(columns: [GridItem(.adaptive(minimum: 300), spacing: 16, alignment: .top)], spacing: 16) {
                ForEach(cameras.cameras, id: \.id) { CameraTile(camera: $0, line: line) }

                ForEach(offered, id: \.name) { offered in
                    Panel(title: offered.name) {
                        Quiet(offered.words)
                        ActionButton(button: offered.button, presses: line.presses, fillsItsRoom: true)
                    }
                }
            }
            .padding(16)
        }
        .onAppear(perform: look)
    }

    private func look() {
        line.ask { $0.readCameras() }
    }
}

private struct CameraTile: View {
    let camera: ShownCameraCard
    let line: Line

    var body: some View {
        WatchedCamera(camera: camera, line: line) { watching in
            Panel(title: camera.name) {
                CameraPicture(camera: camera, watching: watching)
                StateWords(words: camera.state, tone: camera.tone)

                if let trouble = watching.trouble(of: camera) {
                    Quiet(trouble)
                }

                if let button = camera.switch {
                    ActionButton(button: button, presses: line.presses)
                }
            }
        }
    }
}
