import Testing
import TillerMobile

@testable import TillerPhone

private let question = ShownQuestion(
    title: "Cancel benchy.gcode?",
    consequence: "It cannot be resumed.",
    yes: "Cancel it",
    no: "Keep printing",
    isProvisional: false
)

private func changed(_ change: (inout ShownQuestion) -> Void) -> ShownQuestion {
    var changed = question

    change(&changed)

    return changed
}

@MainActor
private final class Pressing {
    let agreed = Guarded<[ShownQuestion?]>([])
    let hand = Hand("pressing")
    var questionNow: ShownQuestion?
    private(set) var presses: Presses!
    private(set) var answers = 0

    init(_ answer: @escaping @Sendable (ShownQuestion?) throws -> Pressed) {
        presses = Presses(
            inOrder: hand,
            press: { [agreed] _, question in
                agreed.with { $0.append(question) }

                return try answer(question)
            },
            questionNow: { [weak self] _ in self?.questionNow }
        )
        presses.afterwards = { [weak self] in self?.answers += 1 }
    }

    isolated deinit {
        hand.finish()
    }

    func areAnswered(_ count: Int) async throws {
        try await until("\(count) answers") { answers == count }
    }

    var given: [ShownQuestion?] {
        agreed.with { $0 }
    }
}

@MainActor
struct PressesTests {
    @Test func `the very question that was asked is given back with the yes`() async throws {
        let pressing = Pressing { $0 == question ? .sent : .asks(question: question) }

        pressing.presses.press(.cancel)
        try await pressing.areAnswered(1)

        #expect(pressing.presses.asked?.question == question)

        pressing.presses.agree()
        try await pressing.areAnswered(2)

        #expect(pressing.given == [nil, question])
        #expect(pressing.presses.asked == nil)
    }

    @Test func `a no sends nothing`() async throws {
        let pressing = Pressing { _ in .asks(question: question) }

        pressing.presses.press(.cancel)
        try await pressing.areAnswered(1)
        pressing.presses.decline()
        pressing.presses.agree()
        pressing.hand.waitForWhatWasAsked()

        #expect(pressing.presses.asked == nil)
        #expect(pressing.given == [nil])
    }

    @Test func `two yeses to one question are one press`() async throws {
        let pressing = Pressing { $0 == nil ? .asks(question: question) : .sent }

        pressing.presses.press(.cancel)
        try await pressing.areAnswered(1)
        pressing.presses.agree()
        pressing.presses.agree()
        pressing.hand.waitForWhatWasAsked()

        #expect(pressing.given.count == 2)
    }

    @Test func `a yes to a question that changed since is asked again`() async throws {
        let another = changed { $0.title = "Cancel bracket.gcode?" }
        let pressing = Pressing { .asks(question: $0 == nil ? question : another) }

        pressing.presses.press(.cancel)
        try await pressing.areAnswered(1)
        pressing.presses.agree()
        try await pressing.areAnswered(2)

        #expect(pressing.presses.asked?.question == another)
    }

    @Test func `a provisional question follows what is found out and a settled one stays`() async throws {
        let provisional = changed { $0.isProvisional = true }
        let settled = changed { $0.consequence = "Nothing speaks against it." }
        let pressing = Pressing { _ in .asks(question: provisional) }

        pressing.presses.press(.cancel)
        try await pressing.areAnswered(1)

        #expect(pressing.presses.asked?.question == provisional)

        pressing.questionNow = settled
        pressing.presses.lookAgain()

        #expect(pressing.presses.asked?.question == settled)

        pressing.questionNow = provisional
        pressing.presses.lookAgain()

        #expect(pressing.presses.asked?.question == settled)
    }

    @Test func `what was found out before the question came up is not missed`() async throws {
        let settled = changed { $0.consequence = "Nothing speaks against it." }
        let pressing = Pressing { _ in .asks(question: changed { $0.isProvisional = true }) }

        pressing.questionNow = settled
        pressing.presses.press(.cancel)
        try await pressing.areAnswered(1)

        #expect(pressing.presses.asked?.question == settled)
    }

    @Test func `an action that cannot be sent at all says why`() async throws {
        let pressing = Pressing { _ in throw MobileError.NotAnAddress(message: "This is not an address.") }

        pressing.presses.press(.pause)
        try await pressing.areAnswered(1)

        #expect(pressing.presses.trouble == "This is not an address.")

        pressing.presses.forgetTheTrouble()

        #expect(pressing.presses.trouble == nil)
    }
}
