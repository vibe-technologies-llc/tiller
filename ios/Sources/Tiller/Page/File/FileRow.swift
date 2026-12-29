import SwiftUI
import TillerMobile
import TillerPhone

struct FileRow: View {
    let file: ShownFile
    let pictures: PictureSource
    let isChosen: Bool?
    let onOpen: () -> Void
    let onMore: () -> Void

    @Environment(\.paint) private var paint

    var body: some View {
        HStack(spacing: 0) {
            Button(action: onOpen) {
                HStack(spacing: 12) {
                    if let isChosen {
                        Image(systemName: isChosen ? "checkmark.circle.fill" : "circle")
                            .foregroundStyle(isChosen ? paint.accent : paint.muted)
                            .accessibilityHidden(true)
                    }

                    PictureOfPrint(path: file.picture, source: pictures, side: 48, isFolder: file.isFolder)

                    VStack(alignment: .leading, spacing: 2) {
                        Text(file.name)
                            .lineLimit(2)
                            .foregroundStyle(file.isBeingPrinted ? paint.accent : paint.text)
                        Quiet(file.facts)
                    }
                    .multilineTextAlignment(.leading)

                    Spacer(minLength: 0)
                }
                .padding(.leading, 16)
                .padding(.vertical, 8)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(file.spoken)
            .accessibilityAddTraits(isChosen == true ? .isSelected : [])

            GlyphButton(glyph: .more, spoken: "More about \(file.name)", onPress: onMore).padding(.trailing, 8)
        }
    }
}
