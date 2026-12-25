import Foundation
import Testing
import TillerMobile

@testable import TillerPhone

private let colours = PrinterViewerColours(panel: "#131313", border: "#2e2e2e", muted: "#a3a3a3", text: "#ededed")

private func layers(_ count: Int, linesEach: Int, feed: Int = 6000) -> String {
    var gcode = "M83\n;TYPE:Outer wall\n"

    for layer in 1...count {
        gcode += "G1 Z\(Double(layer) / 5) F\(feed)\n"
        gcode += String(repeating: "G1 X50 Y50 E1\nG1 X150 Y60 E1\n", count: linesEach)
    }

    return gcode
}

@MainActor
struct ViewerTests {
    @Test func `a picture is asked in pixels within what the boundary paints`() throws {
        let plain = try #require(PictureWish(width: 300, height: 200, scale: 3, colours: colours))
        let large = try #require(PictureWish(width: 3000, height: 3000, scale: 3, colours: colours))

        #expect(plain.area == PrinterPictureArea(widthPixels: 900, heightPixels: 600, density: 3))
        #expect(large.area.widthPixels <= 4096)
        #expect(Int(large.area.widthPixels) * Int(large.area.heightPixels) <= 4096 * 2048)
        #expect(PictureWish(width: 0, height: 10, scale: 3, colours: colours) == nil)
    }

    @Test func `a file is fetched in pieces, a layer is chosen and painted at the asked size`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("tall.gcode", layers(30, linesEach: 1500))

        let line = try #require(try await bench.deskAtThePrinter().line)
        let viewing = line.viewing

        viewing.view("gcodes/tall.gcode")

        try await until("the layers") { viewing.page?.layers == 30 }

        #expect(viewing.piecesRead.with { $0 } > 1)

        viewing.goToLayer(2)

        try await until("the third layer") { viewing.page?.layerNumber == 2 }

        let wish = try #require(PictureWish(width: 200, height: 150, scale: 2, colours: colours))

        viewing.look(for: wish)

        try await until("the whole picture") { viewing.frame?.isWhole == true }

        let frame = try #require(viewing.frame)

        #expect(frame.width == 400)
        #expect(frame.height == 300)
        #expect(frame.pixels.count == 400 * 300 * 4)

        viewing.look(for: nil)

        try await until("no picture") { viewing.frame == nil }
    }

    @Test func `a file that is gone is said, with a way to load it again`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        let line = try #require(try await bench.deskAtThePrinter().line)
        let viewing = line.viewing

        viewing.view("gcodes/never.gcode")

        try await until("the word of it") { viewing.page?.blank?.title == "never.gcode was not read" }

        #expect(viewing.page?.blank?.words == "The file is not on the printer any more.")
        #expect(viewing.page?.blank?.load?.label == "Try again")
    }

    @Test func `another file named in the middle of a fetch ends the first one`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("huge.gcode", layers(200, linesEach: 3000))
        try bench.write("small.gcode", layers(3, linesEach: 5))

        let line = try #require(try await bench.deskAtThePrinter().line)
        let viewing = line.viewing

        viewing.view("gcodes/huge.gcode")

        try await until("the first piece") { viewing.piecesRead.with { $0 } > 0 }

        viewing.view("gcodes/small.gcode")

        try await until("the small one") { viewing.page?.layers == 3 }

        let read = viewing.piecesRead.with { $0 }

        try await Task.sleep(for: .milliseconds(300))

        #expect(viewing.piecesRead.with { $0 } == read)
        #expect(viewing.page?.open?.name == "small.gcode")
    }

    @Test func `stopping a fetch offers to load the file again`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("huge.gcode", layers(200, linesEach: 3000))

        let line = try #require(try await bench.deskAtThePrinter().line)
        let viewing = line.viewing

        viewing.view("gcodes/huge.gcode")

        try await until("the reading") { viewing.page?.blank?.reading != nil }

        viewing.leave()

        try await until("the offer") {
            viewing.page?.blank?.reading == nil && viewing.page?.blank?.load != nil
        }
    }

    @Test func `the file being printed is offered and followed as the print goes on`() async throws {
        let bench = try await Bench()

        defer { bench.end() }

        try bench.write("print.gcode", "G28\nM109 S200\n" + layers(12, linesEach: 20, feed: 900))

        let line = try #require(try await bench.deskAtThePrinter().line)
        let viewing = line.viewing

        line.ask { try? $0.openFolder(folder: "gcodes") }

        try await until("the file") { line.showing.files?.total == 1 }

        let file = try #require(line.showing.files?.rows.first)
        let print = try #require(file.deeds.first { $0.deed == .print }?.action)

        line.presses.press(print)

        try await until("the print") {
            if line.presses.asked?.question.isProvisional == false {
                line.presses.agree()
            }

            return line.showing.job.job != nil
        }

        viewing.appear(keeping: nil)

        try await until("the offer") { viewing.page?.blank?.load?.path == "gcodes/print.gcode" }

        viewing.load(try #require(viewing.page?.blank?.load?.path))

        try await until("followed") { viewing.page?.open?.follows == true }

        let began = try #require(viewing.page?.layerNumber)

        try await until("a higher layer") { (viewing.page?.layerNumber ?? 0) > began }

        viewing.follow(false)
        viewing.goToLayer(0)

        try await until("let go of") { viewing.page?.open?.follows == false && viewing.page?.layerNumber == 0 }
    }
}
