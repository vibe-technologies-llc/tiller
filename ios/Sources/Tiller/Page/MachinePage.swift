import SwiftUI
import TillerMobile
import TillerPhone

struct MachinePage: View {
    let line: Line

    @SceneStorage private var open: String?

    init(line: Line) {
        self.line = line
        _open = SceneStorage("machine.open.\(line.saved.id)")
    }

    var body: some View {
        let machine = line.showing.machine
        let opened = opened(in: machine)

        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if let blank = machine.blank {
                    Empty(glyph: .machine, title: blank.title, words: blank.words) {
                        if blank.canTryAgain {
                            PressButton(label: "Try again") { line.ask { $0.readMachineAgain() } }
                        }
                    }
                } else {
                    NotesOfTheMachine(notes: machine.notes)

                    if let about = machine.about {
                        Panel(title: about.title) { Facts(facts: about.facts) }
                    }

                    LoadPanel(load: machine.load)
                    ServicesPanel(services: machine.services) { open = Opened.service($0).written }
                    PowerPanel(devices: machine.power) { open = Opened.power($0).written }
                    EndstopsPanel(endstops: machine.endstops, ask: machine.askEndstops, presses: line.presses)

                    if let logs = machine.logs {
                        LogsPanel(logs: logs, line: line)
                    }

                    DevicePanels(groups: machine.devices)
                    CanPanel(buses: machine.can, presses: line.presses)

                    if !machine.computerButtons.isEmpty {
                        Panel(title: "The computer") {
                            Deeds(buttons: machine.computerButtons, presses: line.presses)
                        }
                    }

                    if let updates = machine.updates {
                        UpdatesPanel(updates: updates, line: line) { open = Opened.program($0).written }
                    }
                }
            }
            .padding(16)
        }
        .onAppear(perform: read)
        .sheetBelowTheHeader(opened?.title ?? "", isShown: opened != nil, onDismiss: { open = nil }) {
            if let opened {
                OpenedSheet(opened: opened.row, presses: line.presses)
            }
        }
    }

    private func read() {
        line.ask { $0.readMachine() }
    }

    private func opened(in machine: ShownMachine) -> (title: String, row: OpenedRow)? {
        switch open.flatMap(Opened.init(written:)) {
        case .service(let name):
            machine.services?.first { $0.name == name }.map { ($0.name, .service($0)) }
        case .power(let name):
            machine.power?.first { $0.name == name }.map { ($0.name, .power($0)) }
        case .program(let name):
            machine.updates?.rows.first { $0.name == name }.map { ($0.title, .program($0)) }
        case nil:
            nil
        }
    }
}

private enum Opened {
    case service(String)
    case power(String)
    case program(String)

    init?(written: String) {
        let parts = written.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)

        switch (parts.first, parts.last) {
        case ("service", let name?): self = .service(name)
        case ("power", let name?): self = .power(name)
        case ("program", let name?): self = .program(name)
        default: return nil
        }
    }

    var written: String {
        switch self {
        case .service(let name): "service:\(name)"
        case .power(let name): "power:\(name)"
        case .program(let name): "program:\(name)"
        }
    }
}
