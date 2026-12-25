import TillerMobile

final class HandOver: PrinterListener {
    private let waiting = Guarded<Set<PrinterArea>>([])

    @MainActor var read: (Set<PrinterArea>) -> Void = { _ in }

    @MainActor init() {}

    func changed(areas: [PrinterArea]) {
        let isFirst = waiting.with { waiting in
            let wasEmpty = waiting.isEmpty

            waiting.formUnion(areas)

            return wasEmpty && !waiting.isEmpty
        }

        if isFirst {
            onMain(deliver)
        }
    }

    @MainActor
    private func deliver() {
        let areas = waiting.with { waiting in
            defer { waiting = [] }

            return waiting
        }

        read(areas)
    }
}
