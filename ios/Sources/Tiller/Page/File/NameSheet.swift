import SwiftUI

struct NameSheet: View {
    let now: String
    let yes: String
    let onDone: () -> Void
    let onName: (String) -> Void

    @SceneStorage private var typed: String?
    @FocusState private var isTyping: Bool

    init(key: String, now: String, yes: String, onDone: @escaping () -> Void, onName: @escaping (String) -> Void) {
        self.now = now
        self.yes = yes
        self.onDone = onDone
        self.onName = onName
        _typed = SceneStorage(key)
    }

    var body: some View {
        Field(
            label: "Name",
            text: Binding(get: { typed ?? now }, set: { typed = $0 }),
            keyboard: .default,
            onEnter: enter
        )
        .focused($isTyping)
        .onAppear { isTyping = true }

        PressButton(label: yes, look: .primary, fillsItsRoom: true, onPress: enter)
    }

    private func enter() {
        onName(typed ?? now)
        typed = nil
        onDone()
    }
}
