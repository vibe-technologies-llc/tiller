import SwiftUI
import TillerMobile
import TillerPhone

enum OpenedRow {
    case service(ShownService)
    case power(ShownPowerDevice)
    case program(ShownProgram)
}

struct OpenedSheet: View {
    let opened: OpenedRow
    let presses: Presses

    var body: some View {
        switch opened {
        case .service(let service):
            Quiet(service.about)
            StateWords(words: service.headline, tone: service.tone)
            Deeds(buttons: service.buttons, presses: presses)

        case .power(let device):
            Quiet(device.about)
            StateWords(words: device.state, tone: device.tone)

            if let trouble = device.trouble {
                Quiet(trouble)
            }

            if let afterwards = device.afterwards {
                Quiet(afterwards)
            }

            Deeds(buttons: [device.switch].compactMap(\.self), presses: presses)

        case .program(let program):
            AboutProgram(program: program, presses: presses)
        }
    }
}

private struct AboutProgram: View {
    let program: ShownProgram
    let presses: Presses

    var body: some View {
        Text(program.versions).font(.figures)
        StateWords(words: program.headline, tone: program.tone)

        ForEach(program.words.indices, id: \.self) { Quiet(program.words[$0]) }

        ForEach(program.commits.indices, id: \.self) { index in
            let commit = program.commits[index]

            VStack(alignment: .leading, spacing: 2) {
                Text("\(commit.sign) \(commit.subject)").font(.quiet)
                Quiet([commit.about, commit.tag].compactMap(\.self).joined(separator: " · "))
            }
            .accessibilityElement(children: .combine)
        }

        if let packages = program.packages {
            Quiet(packages)
        }

        if let more = program.more {
            Quiet(more)
        }

        Deeds(buttons: program.buttons, presses: presses)
    }
}
