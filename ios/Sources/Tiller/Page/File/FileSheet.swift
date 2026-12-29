import SwiftUI
import TillerMobile
import TillerPhone

struct FileSheet: View {
    private static let here: Set<PrinterFileDeed> = [.print, .enqueue, .view, .download, .rename, .move, .delete]

    let file: ShownFile
    let line: Line
    let onView: () -> Void
    let onMove: () -> Void
    let onDone: () -> Void

    @State private var isRenaming = false

    var body: some View {
        if isRenaming {
            NameSheet(key: "files.rename.\(file.path)", now: file.name, yes: "Rename", onDone: onDone) { name in
                line.presses.press(.files(work: .rename(item: file.path, name: name)))
            }
        } else {
            HStack(spacing: 12) {
                PictureOfPrint(path: file.picture, source: line.pictures, side: 72, isFolder: file.isFolder)
                Quiet(file.facts)
            }

            ForEach(file.deeds.filter { Self.here.contains($0.deed) }, id: \.deed) { deed in
                PressButton(
                    label: deed.label,
                    look: look(of: deed.deed),
                    refused: deed.refused,
                    fillsItsRoom: true,
                    onPress: { press(deed) }
                )

                if let refused = deed.refused {
                    Quiet(refused)
                }
            }
        }
    }

    private func press(_ deed: ShownFileDeed) {
        if deed.deed == .rename {
            isRenaming = true
        } else if deed.deed == .download {
            guard deed.refused == nil else { return }

            line.transfers.download([file.path])
            onDone()
        } else if deed.deed == .move {
            guard deed.refused == nil else { return }

            onMove()
        } else if deed.deed == .view {
            guard deed.refused == nil else { return }

            line.viewing.view(file.path)
            onDone()
            onView()
        } else if let action = deed.action {
            line.presses.press(action)
            onDone()
        }
    }

    private func look(of deed: PrinterFileDeed) -> ButtonLook {
        switch deed {
        case .print: .primary
        case .delete: .danger
        default: .plain
        }
    }
}
