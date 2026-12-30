import Observation
import TillerMobile

@MainActor
@Observable
public final class Showing {
    private static let widthOfAStrip = 296.0
    private static let linesOfTheConsole: UInt32 = 500
    private static let filesAtATime: UInt32 = 60
    private static let queuedAtATime: UInt32 = 60
    private static let printsAtATime: UInt32 = 60
    private static let allRowsOfAMesh = UInt32.max
    private static let filmsAtATime: UInt32 = 12
    private static let changedByAPress: [PrinterArea] = [.print, .byHand, .temperatures, .movement, .outputs, .notices]
    private static let followedByForms: Set<PrinterArea> = [
        .standing, .settings, .receivers, .users, .history, .spools, .notices,
    ]

    public private(set) var standing: ShownStanding
    public private(set) var signIn: ShownSignIn
    public private(set) var dashboard: ShownDashboard
    public private(set) var job: ShownJobCard
    public private(set) var temperatures: ShownTemperatures
    public private(set) var movement: ShownMovement
    public private(set) var outputs: ShownOutputs
    public private(set) var macros: [ShownMacro]
    public private(set) var notices: [ShownNotice]
    public private(set) var console: ShownConsole
    public private(set) var files: ShownFiles?
    public private(set) var queue: ShownQueue
    public private(set) var history: ShownHistory
    public private(set) var printDetails: ShownPrintDetails?
    public private(set) var cameras: ShownCameras
    public private(set) var machine: ShownMachine
    public private(set) var mesh: ShownMesh
    public private(set) var byHand: ShownByHand?
    public private(set) var timelapse: ShownTimelapse
    public private(set) var lights: ShownLights
    public private(set) var pages: [ShownPage]
    public private(set) var settings: ShownSettings
    public private(set) var receivers: ShownReceiversCard?
    public private(set) var prices: ShownEntry?
    public private(set) var arranging: ShownArranging
    public private(set) var users: ShownUsers?
    public private(set) var spool: ShownSpoolCard?
    public private(set) var spoolChoices: ShownSpoolChoices?
    public private(set) var curvesDrawnAnew = 0
    public private(set) var heard = 0

    private let wire: LetGoOn<PrinterConnection>
    private var filesWanted = filesAtATime
    private var queuedWanted = queuedAtATime
    private(set) var printsWanted = printsAtATime
    private(set) var filmsWanted = filmsAtATime
    private var wantsPrices = false

    init(_ wire: LetGoOn<PrinterConnection>) {
        let printer = wire.held

        self.wire = wire
        standing = printer.standing()
        signIn = printer.signingIn()
        dashboard = printer.dashboard()
        job = printer.job()
        temperatures = printer.temperatures()
        movement = printer.movement()
        outputs = printer.outputs()
        macros = printer.macros()
        notices = printer.notices()
        console = printer.console(newest: Self.linesOfTheConsole)
        files = printer.files(first: 0, count: Self.filesAtATime)
        queue = printer.queue(first: 0, count: Self.queuedAtATime)
        history = printer.history(first: 0, count: Self.printsAtATime)
        printDetails = printer.printDetails()
        cameras = printer.cameras()
        machine = printer.machine()
        mesh = printer.bedMesh(firstRow: 0, rows: Self.allRowsOfAMesh)
        byHand = printer.byHand()
        timelapse = printer.timelapse()
        lights = printer.lights(width: Self.widthOfAStrip)
        pages = printer.pages()
        settings = printer.settings()
        receivers = printer.receivers()
        users = printer.users()
        arranging = printer.arranging()
        spool = printer.spoolCard()
        spoolChoices = printer.spoolChoices()
    }

    public func wantPrices() {
        wantsPrices = true
        read(.history)
    }

    public func showMoreFiles() {
        if let files, filesWanted < files.total {
            filesWanted += Self.filesAtATime
            read(.files)
        }
    }

    public func showMoreQueued() {
        if queuedWanted < queue.total {
            queuedWanted += Self.queuedAtATime
            read(.queue)
        }
    }

    func wantsMoreFilms() -> Bool {
        guard timelapse.moreFilms > 0 && filmsWanted <= UInt32(timelapse.films.count) else { return false }

        filmsWanted += Self.filmsAtATime

        return true
    }

    func wantsMorePrints() -> Bool {
        let shown = UInt32(history.rows.count)
        let isThereMore = shown < history.total || !history.isWhole

        guard isThereMore && printsWanted < shown + Self.printsAtATime else { return false }

        printsWanted = shown + Self.printsAtATime
        read(.history)

        return true
    }

    func readWhatIsPressed() {
        Self.changedByAPress.forEach(read)
    }

    func read(_ area: PrinterArea) {
        let printer = wire.held

        if Self.followedByForms.contains(area) {
            heard += 1
        }

        switch area {
        case .standing: standing = printer.standing()
        case .signIn: signIn = printer.signingIn()
        case .dashboard: dashboard = printer.dashboard()
        case .print: job = printer.job()
        case .temperatures: temperatures = printer.temperatures()
        case .movement: movement = printer.movement()
        case .outputs: outputs = printer.outputs()
        case .macros: macros = printer.macros()
        case .notices: notices = printer.notices()
        case .console: console = printer.console(newest: Self.linesOfTheConsole)
        case .files: files = printer.files(first: 0, count: filesWanted)
        case .queue: queue = printer.queue(first: 0, count: queuedWanted)
        case .history:
            history = printer.history(first: 0, count: printsWanted)
            printDetails = printer.printDetails()

            if wantsPrices {
                prices = (try? printer.statistics(span: .all, width: 1, height: 1))?.prices
            }

        case .cameras: cameras = printer.cameras()
        case .settings:
            settings = printer.settings()
            arranging = printer.arranging()
        case .machine: machine = printer.machine()
        case .timelapse: timelapse = printer.timelapse()
        case .lights: lights = printer.lights(width: Self.widthOfAStrip)
        case .pages: pages = printer.pages()
        case .bedMesh: mesh = printer.bedMesh(firstRow: 0, rows: Self.allRowsOfAMesh)
        case .byHand: byHand = printer.byHand()
        case .temperatureCurves: curvesDrawnAnew += 1
        case .spools:
            spool = printer.spoolCard()
            spoolChoices = printer.spoolChoices()

        case .receivers: receivers = printer.receivers()

        case .users: users = printer.users()

        case .likeness, .credential, .pass, .questions, .viewer, .picture:
            break
        }
    }
}
