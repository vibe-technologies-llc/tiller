import Observation
import TillerMobile

@MainActor
@Observable
public final class CommandPrompt {
    public private(set) var shown: ShownCommandLine

    private let commands: any PrinterCommandLineProtocol

    public init(_ commands: any PrinterCommandLineProtocol, restored: String) {
        self.commands = commands
        Self.hand(restored, to: commands)
        shown = commands.shown()
    }

    public func type(_ text: String) {
        if text != shown.text {
            handOver(text)
        }
    }

    public func older() -> String {
        commands.up()

        return follow()
    }

    public func newer() -> String {
        commands.down()

        return follow()
    }

    public func take(_ index: Int) -> String {
        _ = commands.take(index: UInt32(index))

        return follow()
    }

    public func enter() -> String? {
        let script = commands.enter()

        _ = follow()

        return script
    }

    public func send(_ text: String) -> String? {
        handOver(text)

        return enter()
    }

    public func sent() {
        commands.sent()
        _ = follow()
    }

    private static func hand(_ text: String, to commands: any PrinterCommandLineProtocol) {
        commands.typed(text: text, cursor: UInt32(text.utf16.count))
    }

    private func handOver(_ text: String) {
        Self.hand(text, to: commands)
        shown = commands.shown()
    }

    private func follow() -> String {
        shown = commands.shown()

        return shown.text
    }
}
