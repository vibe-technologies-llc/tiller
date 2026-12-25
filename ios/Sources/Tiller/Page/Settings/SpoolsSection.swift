import SwiftUI
import TillerPhone

struct SpoolsSection: View {
    let line: Line

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if line.showing.spool == nil {
                Quiet("Spoolman is not set up for this printer, so no spool is counted.")
            } else {
                SpoolCard(line: line)
            }
        }
        .onAppear { line.ask { $0.readSpools() } }
    }
}
