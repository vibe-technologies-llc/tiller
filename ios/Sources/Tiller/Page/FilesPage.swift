import SwiftUI
import TillerMobile
import TillerPhone

struct FilesPage: View {
    private static let gCodes = "gcodes"

    let desk: Desk
    let line: Line
    let onView: () -> Void

    @SceneStorage private var folder: String
    @SceneStorage private var search: String
    @SceneStorage private var openFile: String?
    @SceneStorage private var isNamingAFolder: Bool
    @SceneStorage private var isChoosing: Bool
    @SceneStorage private var isUploading: Bool
    @SceneStorage private var picked: PickedFiles
    @SceneStorage private var moving: PickedFiles

    init(desk: Desk, line: Line, onView: @escaping () -> Void) {
        let id = line.saved.id

        self.desk = desk
        self.line = line
        self.onView = onView
        _folder = SceneStorage(wrappedValue: Self.gCodes, "files.folder.\(id)")
        _search = SceneStorage(wrappedValue: "", "files.search.\(id)")
        _openFile = SceneStorage("files.open.\(id)")
        _isNamingAFolder = SceneStorage(wrappedValue: false, "files.isNamingAFolder.\(id)")
        _isChoosing = SceneStorage(wrappedValue: false, "files.isChoosing.\(id)")
        _isUploading = SceneStorage(wrappedValue: false, "files.isUploading.\(id)")
        _picked = SceneStorage(wrappedValue: PickedFiles(), "files.picked.\(id)")
        _moving = SceneStorage(wrappedValue: PickedFiles(), "files.moving.\(id)")
    }

    var body: some View {
        let files = line.showing.files
        let file = files?.rows.first { $0.path == openFile }
        let _ = (line.showing.standing, line.showing.job)
        let chosen = isChoosing ? line.printer.chosenFiles(items: picked.paths) : nil

        VStack(spacing: 0) {
            HStack(alignment: .bottom, spacing: 4) {
                Field(label: "Search", text: $search, keyboard: .default, enter: .search)

                if files?.canBeChanged == true {
                    GlyphButton(glyph: .upload, spoken: "Upload") { isUploading = true }
                    GlyphButton(glyph: .newFolder, spoken: "New folder") { isNamingAFolder = true }
                }
            }
            .padding(.leading, 16)
            .padding(.trailing, 8)
            .padding(.top, 8)

            TransferList(transfers: line.transfers, presses: line.presses)

            if let files {
                WayHere(files: files, onOpen: open, onChoose: isChoosing ? nil : { isChoosing = true })

                if let chosen {
                    AsTallAsItsContent(mostHeight: 220) {
                        ChosenBar(
                            chosen: chosen,
                            presses: line.presses,
                            onDownload: { line.transfers.download(chosen.items) },
                            onMove: { moving = PickedFiles(chosen.items) },
                            onDone: stopChoosing
                        )
                    }
                    Rule()
                }

                FileRows(
                    files: files,
                    line: line,
                    chosen: isChoosing ? picked : nil,
                    onAgain: { line.ask { $0.readFilesAgain() } },
                    onOpen: tap,
                    onMore: show
                )
            } else {
                Spacer(minLength: 0)
            }
        }
        .onChange(of: folder, initial: true) { look() }
        .onChange(of: desk.arrived != nil && files?.canBeChanged == false, initial: true) { _, cannotTake in
            if cannotTake {
                open(Self.gCodes)
            }
        }
        .onChange(of: chosen?.folders ?? []) { _, folders in
            line.ask { printer in
                for folder in folders {
                    try? printer.lookIntoFolder(folder: folder, isAllBelow: true)
                }
            }
        }
        .onChange(of: search) { line.ask { [search] in $0.searchFiles(text: search) } }
        .sheetBelowTheHeader(file?.name ?? "", isShown: file != nil, onDismiss: { openFile = nil }) {
            if let file {
                FileSheet(
                    file: file,
                    line: line,
                    onView: onView,
                    onMove: {
                        moving = PickedFiles([file.path])
                        openFile = nil
                    },
                    onDone: { openFile = nil }
                )
            }
        }
        .sheetBelowTheHeader("Move", isShown: !moving.paths.isEmpty, onDismiss: { moving = PickedFiles() }) {
            MoveSheet(items: moving.paths, from: folder, line: line) { moving = PickedFiles() }
        }
        .sheetBelowTheHeader("Upload", isShown: isUploading || desk.arrived != nil, onDismiss: stopUploading) {
            UploadSheet(desk: desk, line: line, folder: folder, onDone: stopUploading)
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
        stopChoosing()
    }

    private func stopUploading() {
        isUploading = false
        desk.forgetTheArrived()
    }

    private func stopChoosing() {
        isChoosing = false
        picked = PickedFiles()
    }

    private func tap(_ file: ShownFile) {
        if isChoosing {
            picked.toggle(file.path)
        } else if file.isFolder {
            open(file.path)
        } else {
            show(file)
        }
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
    let onChoose: (() -> Void)?

    var body: some View {
        HStack(spacing: 4) {
            if let above = files.way.dropLast().last {
                PressButton(label: "↑ \(above.name)", look: .bare, spoken: above.name) { onOpen(above.path) }
            }

            Quiet("\(files.title) · \(files.words)").padding(.vertical, 8)
            Spacer(minLength: 0)

            if let onChoose, files.canBeChanged && !files.rows.isEmpty {
                PressButton(label: "Choose", look: .bare, onPress: onChoose)
            }
        }
        .padding(.horizontal, 16)
    }
}

private struct FileRows: View {
    let files: ShownFiles
    let line: Line
    let chosen: PickedFiles?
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
                        isChosen: chosen?.contains(file.path),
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
