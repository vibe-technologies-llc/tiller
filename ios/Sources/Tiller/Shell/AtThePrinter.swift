import SwiftUI
import TillerPhone

struct AtThePrinter: View {
    private static let low: CGFloat = 480
    private static let cramped: CGFloat = 240
    private static let wide: CGFloat = 600

    let desk: Desk
    let line: Line

    @Environment(\.paint) private var paint
    @SceneStorage("shell.isAtThePrinters") private var isAtThePrinters = false
    @SceneStorage("shell.page") private var page = PageHere.dashboard
    @SceneStorage("shell.pageInTheBar") private var pageInTheBar = PageHere.dashboard
    @State private var isTyping = false

    var body: some View {
        GeometryReader { room in
            let isWide = room.size.width >= Self.wide
            let shape = shape(in: room.size)

            HeaderAbovePage(isHeaderBeside: shape == .onlyTheStop) {
                Header(line: line, hasSeveralPrinters: desk.kept.printers.count > 1, shape: shape) {
                    isAtThePrinters.toggle()
                }
                .zIndex(1)

                VStack(spacing: 0) {
                    Banner(line: line, mostHeight: room.size.height * 0.4)

                    PageAndNavigation(isNavigationBeside: isWide) {
                        VStack(spacing: 0) {
                            if let byHand = line.showing.byHand,
                                page.showsByHandBar(
                                    isActive: true,
                                    isAtThePrinters: isAtThePrinters,
                                    isAskingToSignIn: line.showing.signIn.isAsked
                                )
                            {
                                ByHandBar(byHand: byHand) { page = .bedMesh }
                            }

                            PageWithNotices(areNoticesAbove: isTyping || (!isAtThePrinters && page == .console)) {
                                pageNow(isWide: isWide)
                                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                                Notices(line: line, isCramped: room.size.height < Self.cramped)
                            }
                        }

                        if !isAtThePrinters && (isWide || !isTyping) {
                            Navigation(page: $page, isBeside: isWide, line: line)
                        }
                    }
                }
                .background(paint.ground)
                .withSheetsOverIt {
                    Question(presses: line.presses)
                    ReplacingQuestion(transfers: line.transfers)
                    LeavingQuestion(desk: desk)
                }
                .clipped()
            }
        }
        .onChange(of: page, initial: true) {
            if page.isInTheBar {
                pageInTheBar = page
            }
        }
        .onChange(of: desk.arrived != nil, initial: true) { _, hasArrived in
            if hasArrived {
                isAtThePrinters = false
                page = .files
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
            isTyping = true
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
            isTyping = false
        }
    }

    @ViewBuilder
    private func pageNow(isWide: Bool) -> some View {
        if isAtThePrinters {
            PrintersPage(desk: desk) { isAtThePrinters = false }
        } else {
            OpenPage(
                desk: desk,
                page: page,
                line: line,
                isWide: isWide,
                before: pageInTheBar,
                onBack: { page = pageInTheBar },
                onView: { page = .viewer }
            )
        }
    }

    private func shape(in room: CGSize) -> HeaderShape {
        if isTyping && room.height < Self.cramped {
            .onlyTheStop
        } else if room.height < Self.low || room.width >= Self.wide {
            .low
        } else {
            .tall
        }
    }
}
