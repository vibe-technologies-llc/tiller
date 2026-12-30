import SwiftUI
import TillerPhone

struct Shell: View {
    let desk: Desk

    @Environment(\.paint) private var paint

    var body: some View {
        ZStack {
            paint.ground.ignoresSafeArea()

            if let line = desk.line {
                AtThePrinter(desk: desk, line: line).id(line.saved.id)
            } else if desk.isOpening {
                paint.ground
            } else {
                PrintersPage(desk: desk) {}
                    .background(paint.ground)
                    .withSheetsOverIt()
            }
        }
    }
}
