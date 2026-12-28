import Observation
import TillerMobile

public struct Asked: Sendable {
    public let action: PrinterAction
    public let question: ShownQuestion
}

@MainActor
@Observable
public final class Presses {
    typealias Press = @Sendable (PrinterAction, ShownQuestion?) throws -> Pressed
    typealias QuestionNow = @MainActor (PrinterAction) -> ShownQuestion?

    public private(set) var asked: Asked?
    public private(set) var trouble: String?
    public private(set) var declined = 0

    private let inOrder: Hand
    private let press: Press
    private let questionNow: QuestionNow

    @ObservationIgnored var afterwards: @MainActor () -> Void = {}

    init(inOrder: Hand, press: @escaping Press, questionNow: @escaping QuestionNow) {
        self.inOrder = inOrder
        self.press = press
        self.questionNow = questionNow
    }

    public func press(_ action: PrinterAction, answered: @escaping @MainActor @Sendable () -> Void = {}) {
        send(action, agreedTo: nil, answered: answered)
    }

    public func agree() {
        guard let asked else { return }

        self.asked = nil
        send(asked.action, agreedTo: asked.question) {}
    }

    public func decline() {
        asked = nil
        declined += 1
    }

    public func forgetTheTrouble() {
        trouble = nil
    }

    func lookAgain() {
        guard let shown = asked, shown.question.isProvisional else { return }

        if let question = questionNow(shown.action) {
            asked = Asked(action: shown.action, question: question)
        }
    }

    private func send(
        _ action: PrinterAction,
        agreedTo question: ShownQuestion?,
        answered: @escaping @MainActor @Sendable () -> Void
    ) {
        inOrder.run { [self, press] in
            let answer = Result { try press(action, question) }

            onMain { [self] in
                hear(answer, to: action)
                answered()
            }
        }
    }

    private func hear(_ answer: Result<Pressed, any Error>, to action: PrinterAction) {
        switch answer {
        case .success(.asks(let question)):
            asked = Asked(action: action, question: question)
            lookAgain()
        case .success(.sent), .success(.refused): break
        case .failure(let error): trouble = wordsOf(error)
        }

        afterwards()
    }
}
