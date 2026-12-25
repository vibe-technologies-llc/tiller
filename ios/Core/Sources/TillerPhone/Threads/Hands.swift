struct Hands: Sendable {
    let stopping = Hand("stopping", isUrgent: true)
    let keeping = Hand("keeping")
}
