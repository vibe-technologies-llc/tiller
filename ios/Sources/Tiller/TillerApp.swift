import SwiftUI
import TillerPhone

@main
struct TillerApp: App {
    @Environment(\.scenePhase) private var phase
    @State private var desk = Desk(
        folder: .applicationSupportDirectory.appending(path: "tiller"),
        downloads: .documentsDirectory
    )

    var body: some Scene {
        WindowGroup {
            Themed(desk: desk) { Shell(desk: desk) }
                .onOpenURL { desk.takeIn($0) }
        }
        .onChange(of: phase, initial: true) {
            switch phase {
            case .active: desk.comesToTheFront()
            case .background: goToTheBack()
            default: break
            }
        }
    }

    private func goToTheBack() {
        let time = TimeInTheBack()

        desk.goesToTheBack { time.isNoLongerNeeded() }
    }
}
