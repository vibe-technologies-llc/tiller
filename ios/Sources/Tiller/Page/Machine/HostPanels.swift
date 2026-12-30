import SwiftUI
import TillerMobile
import TillerPhone

struct NotesOfTheMachine: View {
    let notes: [ShownNote]

    var body: some View {
        ForEach(notes.indices, id: \.self) { index in
            VStack(alignment: .leading, spacing: 4) {
                StateWords(words: notes[index].title, tone: notes[index].tone)
                Quiet(notes[index].words)
            }
        }
    }
}

struct LoadPanel: View {
    let load: [ShownLoad]

    var body: some View {
        if !load.isEmpty {
            Panel(title: "Load") {
                ForEach(load, id: \.name) { row in
                    VStack(alignment: .leading, spacing: 2) {
                        HStack {
                            Text(row.name)
                            Spacer(minLength: 12)
                            Text(row.now).font(.figures)
                        }

                        Quiet(row.beside)
                    }
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(row.spoken)
                }
            }
        }
    }
}

struct ServicesPanel: View {
    let services: [ShownService]?
    let onOpen: (String) -> Void

    var body: some View {
        if let services {
            Panel(title: "Services") {
                if services.isEmpty {
                    Quiet("No services")
                }

                ForEach(services, id: \.name) { service in
                    OpenRow {
                        onOpen(service.name)
                    } content: {
                        Text(service.name)
                        StateWords(words: service.headline, tone: service.tone)
                    }
                }
            }
        }
    }
}

struct PowerPanel: View {
    let devices: [ShownPowerDevice]?
    let onOpen: (String) -> Void

    var body: some View {
        if let devices, !devices.isEmpty {
            Panel(title: "Power") {
                ForEach(devices, id: \.name) { device in
                    OpenRow {
                        onOpen(device.name)
                    } content: {
                        Text(device.name)
                        StateWords(words: device.state, tone: device.tone)
                    }
                }
            }
        }
    }
}

struct EndstopsPanel: View {
    let endstops: ShownEndstops?
    let ask: ShownButton
    let presses: Presses

    var body: some View {
        Panel(title: "Endstops") {
            if let endstops {
                ForEach(endstops.rows, id: \.name) { row in
                    HStack {
                        Text(row.name)
                        Spacer(minLength: 12)
                        StateWords(words: row.state, tone: row.isTriggered ? .warning : .quiet)
                    }
                    .accessibilityElement(children: .combine)
                }

                Quiet(endstops.asked)
            }

            Deeds(buttons: [ask], presses: presses)
        }
    }
}

struct LogsPanel: View {
    let logs: ShownLogs
    let line: Line

    var body: some View {
        Panel(title: "Logs") {
            if let blank = logs.blank {
                Quiet(blank)
            }

            ForEach(logs.rows, id: \.name) { log in
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(log.name)
                        Quiet("\(log.changed) · \(log.size)")
                    }

                    Spacer(minLength: 0)

                    if let file = line.logs.file, line.logs.name == log.name {
                        ShareLink(item: file, subject: Text(log.name)) {
                            Text("Open")
                                .frame(minWidth: 44, minHeight: 44)
                        }
                        .accessibilityLabel("Open \(log.name)")
                    } else {
                        PressButton(label: "Open", spoken: "Open \(log.name)") { line.logs.open(log) }
                    }
                }
            }

            if let older = logs.older {
                Quiet(older)
            }

            if let free = logs.free {
                Quiet(free)
            }

            if line.logs.isOpening {
                Quiet("Opening the log")
            }

            if let trouble = line.logs.trouble {
                Quiet(trouble)
            }

            Deeds(buttons: [logs.rollOver], presses: line.presses)
        }
    }
}

struct DevicePanels: View {
    let groups: [ShownDeviceGroup]

    var body: some View {
        ForEach(groups, id: \.title) { group in
            Panel(title: group.title) {
                if group.rows.isEmpty {
                    Quiet(group.blank)
                }

                DeviceRows(rows: group.rows)
            }
        }
    }
}

struct CanPanel: View {
    let buses: [ShownCanBus]
    let presses: Presses

    var body: some View {
        if !buses.isEmpty {
            Panel(title: "CAN bus") {
                ForEach(buses, id: \.interface) { bus in
                    Text(bus.interface).font(.strongWords)
                    Quiet(bus.words)
                    DeviceRows(rows: bus.boards ?? [])
                    Deeds(buttons: [bus.look], presses: presses)
                }
            }
        }
    }
}

private struct DeviceRows: View {
    let rows: [ShownDevice]

    var body: some View {
        ForEach(rows.indices, id: \.self) { index in
            VStack(alignment: .leading, spacing: 2) {
                Text(rows[index].name)
                Quiet(rows[index].words)

                if let path = rows[index].path {
                    Text(path).font(.smallCode).textSelection(.enabled)
                }
            }
            .accessibilityElement(children: .combine)
        }
    }
}
