import SwiftUI
import TillerMobile
import TillerPhone

struct PrintCard: View {
    let title: String
    let line: Line

    var body: some View {
        let shown = line.showing.job

        Panel(title: title, isOld: shown.job?.isOld == true) {
            if let job = shown.job {
                Print(job: job, line: line)
            } else {
                Empty(glyph: .printer, title: shown.blank.title, words: shown.blank.words)
            }
        }
    }
}

private struct Print: View {
    let job: ShownJob
    let line: Line

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            PictureOfPrint(path: job.picture, source: line.pictures, side: 96)

            VStack(alignment: .leading, spacing: 4) {
                Text(job.name).font(.heading).lineLimit(3)
                StateWords(words: job.headline, tone: job.tone)

                if !job.message.isEmpty {
                    Quiet(job.message)
                }
            }
        }

        if job.isUnderWay {
            Progress(job: job)
        }

        Facts(facts: job.facts)

        if let afterwards = job.afterwards {
            Quiet(afterwards.words)
            ActionButton(button: afterwards.callOff, presses: line.presses)
        }

        Beside {
            ActionButton(button: job.next, presses: line.presses, look: lookOfTheNext, fillsItsRoom: true)

            if let cancel = job.cancel {
                ActionButton(button: cancel, presses: line.presses, look: .danger, fillsItsRoom: true)
            }
        }
    }

    private var lookOfTheNext: ButtonLook {
        if case .pause = job.next.action {
            .plain
        } else {
            .primary
        }
    }
}

private struct Progress: View {
    let job: ShownJob

    @Environment(\.paint) private var paint

    var body: some View {
        VStack(spacing: 6) {
            HStack(alignment: .lastTextBaseline) {
                Text(job.share).font(.share)
                Spacer(minLength: 12)

                if let left = job.left {
                    Quiet("\(left) left")
                }
            }
            .accessibilityElement(children: .combine)

            ProgressView(value: min(max(job.fraction, 0), 1))
                .tint(paint.of(job.tone))
                .accessibilityHidden(true)
        }
    }
}

private struct Facts: View {
    let facts: [ShownFact]

    @Environment(\.paint) private var paint
    @Environment(\.dynamicTypeSize) private var size

    var body: some View {
        let column = GridItem(.flexible(), spacing: 12, alignment: .topLeading)

        LazyVGrid(
            columns: Array(repeating: column, count: size.isAccessibilitySize ? 1 : 2),
            alignment: .leading,
            spacing: 8
        ) {
            ForEach(facts, id: \.label) { fact in
                VStack(alignment: .leading, spacing: 2) {
                    Text(fact.label).font(.label).foregroundStyle(paint.muted)
                    Text(fact.value).font(.figures)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
