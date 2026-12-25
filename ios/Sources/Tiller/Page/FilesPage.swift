import SwiftUI
import TillerMobile
import TillerPhone

struct FilesPage: View {
    private static let gCodes = "gcodes"

    let line: Line
    let onView: () -> Void

    @SceneStorage private var folder: String
    @SceneStorage private var search: String
    @SceneStorage private var openFile: String?
    @SceneStorage private var isNamingAFolder: Bool

    init(line: Line, onView: @escaping () -> Void) {
        let id = line.saved.id

        self.line = line
        self.onView = onView
        _folder = SceneStorage(wrappedValue: Self.gCodes, "files.folder.\(id)")
        _search = SceneStorage(wrappedValue: "", "files.search.\(id)")
        _openFile = SceneStorage("files.open.\(id)")
        _isNamingAFolder = SceneStorage(wrappedValue: false, "files.isNamingAFolder.\(id)")
    }

    var body: some View {
        let files = line.showing.files
        let file = files?.rows.first { $0.path == openFile }

        VStack(spacing: 0) {
            HStack(alignment: .bottom, spacing: 4) {
                Field(label: "Search", text: $search, keyboard: .default, enter: .search)

                if files?.canBeChanged == true {
                    GlyphButton(glyph: .newFolder, spoken: "New folder") { isNamingAFolder = true }
                }
            }
            .padding(.leading, 16)
            .padding(.trailing, 8)
            .padding(.top, 8)

            if let files {
                WayHere(files: files, onOpen: open)
                FileRows(
                    files: files,
                    line: line,
                    onAgain: { line.ask { $0.readFilesAgain() } },
                    onOpen: { $0.isFolder ? open($0.path) : show($0) },
                    onMore: show
                )
            } else {
                Spacer(minLength: 0)
            }
        }
        .onChange(of: folder, initial: true) { look() }
        .onChange(of: search) { line.ask { [search] in $0.searchFiles(text: search) } }
        .sheetBelowTheHeader(file?.name ?? "", isShown: file != nil, onDismiss: { openFile = nil }) {
            if let file {
                FileSheet(file: file, line: line, onView: onView) { openFile = nil }
            }
        }
        .sheetBelowTheHeader("New folder", isShown: isNamingAFolder, onDismiss: { isNamingAFolder = false }) {
            NameSheet(key: "files.newFolder", now: "", yes: "Create", onDone: { isNamingAFolder = false }) { name in
                line.presses.press(.files(work: .newFolder(folder: folder, name: name)))
            }
        }
    }

    private func open(_ path: String) {
        search = ""
        folder = path
    }

    private func show(_ file: ShownFile) {
        openFile = file.path
    }

    private func look() {
        line.ask { [folder, search] printer in
            try? printer.openFolder(folder: folder)

            if !search.isEmpty {
                printer.searchFiles(text: search)
            }
        }
    }
}

private struct WayHere: View {
    let files: ShownFiles
    let onOpen: (String) -> Void

    var body: some View {
        HStack(spacing: 4) {
            if let above = files.way.dropLast().last {
                PressButton(label: "↑ \(above.name)", look: .bare, spoken: above.name) { onOpen(above.path) }
            }

            Quiet("\(files.title) · \(files.words)").padding(.vertical, 8)
            Spacer(minLength: 0)
        }
        .padding(.horizontal, 16)
    }
}

private struct FileRows: View {
    let files: ShownFiles
    let line: Line
    let onAgain: () -> Void
    let onOpen: (ShownFile) -> Void
    let onMore: (ShownFile) -> Void

    var body: some View {
        ScrollView {
            if let blank = files.blank {
                Empty(glyph: .files, title: blank.title, words: blank.words) {
                    if blank.canTryAgain {
                        PressButton(label: "Try again", onPress: onAgain)
                    }
                }
            }

            LazyVStack(spacing: 0) {
                ForEach(files.rows, id: \.path) { file in
                    FileRow(
                        file: file,
                        pictures: line.pictures,
                        onOpen: { onOpen(file) },
                        onMore: { onMore(file) }
                    )
                    Rule()
                }

                Color.clear
                    .frame(height: 1)
                    .id(files.rows.count)
                    .onAppear(perform: line.showing.showMoreFiles)
                    .accessibilityHidden(true)
            }
        }
        .scrollDismissesKeyboard(.interactively)
    }
}
