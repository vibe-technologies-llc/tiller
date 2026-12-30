import Testing
import TillerMobile

@testable import TillerPhone

@MainActor
struct ByHandTests {
    @Test func `the bar stands on every page except bed mesh, printers and the login`() {
        for page in PageHere.allCases {
            let expected = page != .bedMesh

            #expect(page.showsByHandBar(isActive: true, isAtThePrinters: false, isAskingToSignIn: false) == expected)
            #expect(!page.showsByHandBar(isActive: false, isAtThePrinters: false, isAskingToSignIn: false))
            #expect(!page.showsByHandBar(isActive: true, isAtThePrinters: true, isAskingToSignIn: false))
            #expect(!page.showsByHandBar(isActive: true, isAtThePrinters: false, isAskingToSignIn: true))
        }
    }

    @Test func `a manual probe shows the card and bar, keeps quick steps in order, and ends on accept and abort`()
        async throws
    {
        let bench = try await Bench()

        defer { bench.end() }

        let desk = try await bench.deskAtThePrinter()
        let line = try #require(desk.line)

        #expect(line.showing.byHand == nil)

        line.send("G28") { _ in }

        try await until("all axes homed") {
            !line.showing.movement.axes.isEmpty && line.showing.movement.axes.allSatisfy(\.isHomed)
        }

        line.send("G1 Z5 F600\nMANUAL_PROBE") { _ in }

        try await until("manual probe active") { line.showing.byHand != nil }

        let shown = try #require(line.showing.byHand)

        #expect(shown.title == "Manual Z probe")
        #expect(!shown.isOld)
        #expect(shown.height == "5.000 mm")
        #expect(shown.barSummary == "Manual Z probe · 5.000 mm")
        #expect(shown.barOpen == "Open bed mesh")
        #expect(shown.lowerSteps.count == 4)
        #expect(shown.raiseSteps.count == 4)
        #expect(
            PageHere.dashboard.showsByHandBar(
                isActive: line.showing.byHand != nil,
                isAtThePrinters: false,
                isAskingToSignIn: line.showing.signIn.isAsked
            )
        )
        #expect(
            !PageHere.bedMesh.showsByHandBar(
                isActive: line.showing.byHand != nil,
                isAtThePrinters: false,
                isAskingToSignIn: line.showing.signIn.isAsked
            )
        )

        line.presses.press(shown.lowerSteps[0].button.action)
        line.presses.press(shown.lowerSteps[1].button.action)

        try await until("both quick steps applied in order") {
            line.showing.byHand?.height == "3.900 mm" && line.showing.byHand?.upper == "4.000 mm"
        }

        let afterSteps = try #require(line.showing.byHand)

        line.presses.press(afterSteps.accept.button.action)

        try await until("accept ends the manual probe") {
            line.showing.byHand == nil && line.presses.asked == nil
        }

        line.send("G1 Z5 F600\nMANUAL_PROBE") { _ in }

        try await until("second manual probe active") { line.showing.byHand != nil }

        let second = try #require(line.showing.byHand)

        line.presses.press(second.abort.button.action)

        try await until("abort ends the manual probe") {
            line.showing.byHand == nil && line.presses.asked == nil
        }
    }
}
