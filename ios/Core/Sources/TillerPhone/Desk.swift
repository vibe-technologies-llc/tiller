import Foundation
import Observation
import TillerMobile

@MainActor
@Observable
public final class Desk {
    public private(set) var kept: Kept
    public private(set) var cannotBeRead: Bool
    public private(set) var isNotSaved = false
    public private(set) var line: Line?
    public private(set) var troubleOfOpening: String?
    public private(set) var lookChanged = 0

    public let look: PrinterLook

    private let hands = Hands()
    private let store: PrinterStore
    private var isInFront = false

    public init(folder: URL) {
        let store = PrinterStore(folder.appendingPathComponent("printers.json"))
        let read = store.read()

        self.store = store
        kept = read ?? Kept()
        cannotBeRead = read == nil
        look = PrinterLook.fromWhatWasKept(text: read?.look ?? "")
        openTheKeptOne()
    }

    public func comesToTheFront() {
        if isInFront {
            line?.lookNow()
        } else {
            isInFront = true
            line?.connect()
        }
    }

    public func goesToTheBack(_ done: @escaping @MainActor @Sendable () -> Void = {}) {
        isInFront = false

        if let line {
            line.disconnect { onMain(done) }
        } else {
            hands.keeping.run { onMain(done) }
        }
    }

    public func open(_ printer: SavedPrinter) {
        if line?.saved.id != printer.id {
            keep { $0.open = printer.id }
            openTheKeptOne()
        }
    }

    public func add(name: String, address: String, authority: String?) {
        let printer = SavedPrinter(id: UUID().uuidString, name: name, address: address, authority: authority)

        keep {
            $0.printers.append(printer)
            $0.open = printer.id
        }
        openTheKeptOne()
    }

    public func change(_ printer: SavedPrinter) {
        keep { $0.printers = $0.printers.map { $0.id == printer.id ? printer : $0 } }

        if kept.open == printer.id {
            openTheKeptOne()
        }
    }

    public func remove(_ printer: SavedPrinter) {
        let isOpen = kept.open == printer.id

        keep {
            $0.printers.removeAll { $0.id == printer.id }

            if isOpen {
                $0.open = $0.printers.first?.id
            }
        }

        if isOpen {
            openTheKeptOne()
        }
    }

    public func startANewList() {
        hands.keeping.run { [self, store] in
            let isAside = store.putAsideWhatCannotBeRead()

            onMain { [self] in
                cannotBeRead = !isAside
                keep { _ in }
            }
        }
    }

    public func choose(look index: Int, isDarkAround: Bool) {
        look.choose(index: UInt32(index), isDarkAround: isDarkAround)
        keepTheLook()
    }

    public func pick(theme id: String) {
        guard let line else { return }

        line.ask { [look, weak self] printer in
            _ = look.pick(printer: printer, id: id)

            onMain { self?.keepTheLook() }
        }
    }

    private func openTheKeptOne() {
        line?.leave()
        line = nil
        troubleOfOpening = nil

        guard let printer = kept.printers.first(where: { $0.id == kept.open }) else { return }

        do {
            line = try Line(printer, hands: hands) { [weak self] in self?.hear($0, $1) }
        } catch {
            troubleOfOpening = wordsOf(error)
        }

        if isInFront {
            line?.connect()
        }
    }

    private func hear(_ line: Line, _ area: PrinterArea) {
        if area == .likeness {
            keepTheLikeness(of: line)
        } else if area == .settings, look.follow(printer: line.printer) {
            keepTheLook()
        }
    }

    private func keepTheLikeness(of line: Line) {
        guard let likeness = line.printer.likeness(),
            let index = kept.printers.firstIndex(where: { $0.id == line.saved.id }),
            kept.printers[index].likeness != likeness
        else { return }

        keep { $0.printers[index].likeness = likeness }
    }

    private func keepTheLook() {
        lookChanged += 1
        keep { $0.look = look.toBeKept() }
    }

    private func keep(_ change: (inout Kept) -> Void) {
        change(&kept)

        hands.keeping.run { [self, store, kept] in
            let isSaved = store.write(kept)

            onMain { [self] in isNotSaved = !isSaved }
        }
    }
}
