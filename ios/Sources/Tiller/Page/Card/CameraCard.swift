import SwiftUI
import TillerPhone

struct CameraCard: View {
    let title: String
    let line: Line

    var body: some View {
        VStack(spacing: 0) {
            if let camera = line.showing.cameras.cameras.first {
                Panel(title: camera.name.isEmpty ? title : camera.name) { CameraPicture(camera: camera, line: line) }
            }
        }
        .onAppear { line.ask { $0.readCameras() } }
    }
}
