import SwiftUI
import TillerMobile
import TillerPhone
import UIKit

struct UploadSheet: View {
    let desk: Desk
    let line: Line
    let folder: String
    let onDone: () -> Void

    @Environment(\.scenePhase) private var phase
    @Environment(\.paint) private var paint
    @State private var found: [PhoneFile]?
    @State private var chosen: [String] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Quiet("Into \(folder).")

            if let trouble = desk.arrived?.trouble {
                Text(trouble).foregroundStyle(paint.danger)
            }

            if let found {
                if found.isEmpty {
                    Quiet(
                        "Nothing to upload. Put a file in the Files app under On My \(UIDevice.current.model) › tiller, "
                            + "or share it to tiller with Open in tiller in another app.")
                }

                ForEach(found) { file in
                    choice(of: file)
                    Rule()
                }
            }

            Beside {
                PressButton(label: "Cancel", fillsItsRoom: true, onPress: onDone)
                PressButton(
                    label: chosen.count > 1 ? "Upload \(chosen.count) files" : "Upload",
                    look: .primary,
                    refused: chosen.isEmpty ? "Choose a file first" : nil,
                    fillsItsRoom: true
                ) {
                    if !chosen.isEmpty {
                        line.transfers.upload(chosen, into: folder)
                        onDone()
                    }
                }
            }
        }
        .onAppear(perform: read)
        .onChange(of: phase) {
            if phase == .active {
                read()
            }
        }
        .onChange(of: desk.arrived, initial: true) {
            for path in desk.arrived?.paths ?? [] where !chosen.contains(path) {
                chosen.append(path)
            }

            read()
        }
    }

    private func choice(of file: PhoneFile) -> some View {
        let isChosen = chosen.contains(file.path)

        return Button {
            if isChosen {
                chosen.removeAll { $0 == file.path }
            } else {
                chosen.append(file.path)
            }
        } label: {
            HStack(spacing: 12) {
                Image(systemName: isChosen ? "checkmark.circle.fill" : "circle")
                    .foregroundStyle(isChosen ? paint.accent : paint.muted)
                    .accessibilityHidden(true)

                VStack(alignment: .leading, spacing: 2) {
                    Text(file.name).lineLimit(2)
                    Quiet(
                        file.folder.isEmpty
                            ? sizeInWords(bytes: file.size) : "\(file.folder) · \(sizeInWords(bytes: file.size))")
                }
                .multilineTextAlignment(.leading)

                Spacer(minLength: 0)
            }
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    private func read() {
        line.transfers.listPhoneFiles { files in
            found = files
            chosen = chosen.filter { path in files.contains { $0.path == path } }
        }
    }
}
