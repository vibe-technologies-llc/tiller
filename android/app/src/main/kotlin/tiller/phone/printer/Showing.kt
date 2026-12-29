package tiller.phone.printer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.tiller_mobile.PrinterArea
import uniffi.tiller_mobile.PrinterConnectionInterface

private const val WIDTH_OF_A_STRIP = 296.0
private const val LINES_OF_THE_CONSOLE = 500u
private const val FILES_AT_A_TIME = 60u
private const val QUEUED_AT_A_TIME = 60u
private const val PRINTS_AT_A_TIME = 60u
private const val ROWS_OF_THE_MESH = 1000u
private const val FILMS_AT_A_TIME = 12u
private val CHANGED_BY_A_PRESS =
    listOf(
        PrinterArea.PRINT,
        PrinterArea.BY_HAND,
        PrinterArea.TEMPERATURES,
        PrinterArea.MOVEMENT,
        PrinterArea.OUTPUTS,
        PrinterArea.NOTICES,
    )

class Showing(private val printer: PrinterConnectionInterface) {
    var standing by mutableStateOf(printer.standing())
        private set

    var signIn by mutableStateOf(printer.signingIn())
        private set

    var dashboard by mutableStateOf(printer.dashboard())
        private set

    var job by mutableStateOf(printer.job())
        private set

    var temperatures by mutableStateOf(printer.temperatures())
        private set

    var movement by mutableStateOf(printer.movement())
        private set

    var outputs by mutableStateOf(printer.outputs())
        private set

    var macros by mutableStateOf(printer.macros())
        private set

    var notices by mutableStateOf(printer.notices())
        private set

    var console by mutableStateOf(printer.console(LINES_OF_THE_CONSOLE))
        private set

    var files by mutableStateOf(printer.files(0u, FILES_AT_A_TIME))
        private set

    var filesHeard by mutableIntStateOf(0)
        private set

    var cameras by mutableStateOf(printer.cameras())
        private set

    var settings by mutableStateOf(printer.settings())
        private set

    var settingsRead by mutableIntStateOf(0)
        private set

    var arranging by mutableStateOf(printer.arranging())
        private set

    var receivers by mutableStateOf(printer.receivers())
        private set

    var receiverCode by mutableStateOf(printer.receiverCode())
        private set

    var users by mutableStateOf(printer.users())
        private set

    var historyRead by mutableIntStateOf(0)
        private set

    var queue by mutableStateOf(printer.queue(0u, QUEUED_AT_A_TIME))
        private set

    var history by mutableStateOf(printer.history(0u, PRINTS_AT_A_TIME))
        private set

    var printDetails by mutableStateOf(printer.printDetails())
        private set

    var machine by mutableStateOf(printer.machine())
        private set

    var mesh by mutableStateOf(printer.bedMesh(0u, ROWS_OF_THE_MESH))
        private set

    var byHand by mutableStateOf(printer.byHand())
        private set

    var timelapse by mutableStateOf(printer.timelapse())
        private set

    var lights by mutableStateOf(printer.lights(WIDTH_OF_A_STRIP))
        private set

    var pages by mutableStateOf(printer.pages())
        private set

    var viewer by mutableStateOf(printer.viewer())
        private set

    var picturesPainted by mutableIntStateOf(0)
        private set

    var filmsWanted = FILMS_AT_A_TIME
        private set

    var printsWanted = PRINTS_AT_A_TIME
        private set

    var spool by mutableStateOf(printer.spoolCard())
        private set

    var spoolChoices by mutableStateOf(printer.spoolChoices())
        private set

    var curvesDrawnAnew by mutableIntStateOf(0)
        private set

    private var filesWanted = FILES_AT_A_TIME
    private var queuedWanted = QUEUED_AT_A_TIME

    fun showMoreFiles() {
        val total = files?.total ?: return

        if (filesWanted < total) {
            filesWanted += FILES_AT_A_TIME
            read(PrinterArea.FILES)
        }
    }

    fun showMoreQueued() {
        if (queuedWanted < queue.total) {
            queuedWanted += QUEUED_AT_A_TIME
            read(PrinterArea.QUEUE)
        }
    }

    fun showMoreFilms(): UInt {
        filmsWanted += FILMS_AT_A_TIME

        return filmsWanted
    }

    fun showMorePrints(): UInt? {
        val wanted = morePrints(printsWanted, history.rows.size, history.total, history.isWhole, PRINTS_AT_A_TIME)

        if (wanted != null) {
            printsWanted = wanted
            read(PrinterArea.HISTORY)
        }

        return wanted
    }

    fun readWhatIsPressed() = CHANGED_BY_A_PRESS.forEach(::read)

    fun read(area: PrinterArea) {
        when (area) {
            PrinterArea.STANDING -> standing = printer.standing()
            PrinterArea.SIGN_IN -> signIn = printer.signingIn()
            PrinterArea.DASHBOARD -> dashboard = printer.dashboard()
            PrinterArea.PRINT -> job = printer.job()
            PrinterArea.TEMPERATURES -> temperatures = printer.temperatures()
            PrinterArea.MOVEMENT -> movement = printer.movement()
            PrinterArea.OUTPUTS -> outputs = printer.outputs()
            PrinterArea.MACROS -> macros = printer.macros()
            PrinterArea.NOTICES -> notices = printer.notices()
            PrinterArea.CONSOLE -> console = printer.console(LINES_OF_THE_CONSOLE)
            PrinterArea.FILES -> {
                files = printer.files(0u, filesWanted)
                filesHeard += 1
            }
            PrinterArea.CAMERAS -> cameras = printer.cameras()
            PrinterArea.SETTINGS -> {
                settings = printer.settings()
                arranging = printer.arranging()
                settingsRead += 1
            }

            PrinterArea.QUEUE -> queue = printer.queue(0u, queuedWanted)

            PrinterArea.HISTORY -> {
                history = printer.history(0u, printsWanted)
                printDetails = printer.printDetails()
                historyRead += 1
            }
            PrinterArea.TEMPERATURE_CURVES -> curvesDrawnAnew += 1
            PrinterArea.SPOOLS -> {
                spool = printer.spoolCard()
                spoolChoices = printer.spoolChoices()
            }
            PrinterArea.MACHINE -> machine = printer.machine()
            PrinterArea.BED_MESH -> mesh = printer.bedMesh(0u, ROWS_OF_THE_MESH)
            PrinterArea.BY_HAND -> byHand = printer.byHand()
            PrinterArea.TIMELAPSE -> timelapse = printer.timelapse()
            PrinterArea.LIGHTS -> lights = printer.lights(WIDTH_OF_A_STRIP)
            PrinterArea.PAGES -> pages = printer.pages()
            PrinterArea.VIEWER -> viewer = printer.viewer()
            PrinterArea.PICTURE -> picturesPainted += 1

            PrinterArea.RECEIVERS -> {
                receivers = printer.receivers()
                receiverCode = printer.receiverCode()
            }

            PrinterArea.USERS -> users = printer.users()

            PrinterArea.LIKENESS,
            PrinterArea.CREDENTIAL,
            PrinterArea.PASS,
            PrinterArea.QUESTIONS -> Unit
        }
    }
}
