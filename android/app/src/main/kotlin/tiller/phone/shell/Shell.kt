package tiller.phone.shell

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import tiller.phone.Desk
import tiller.phone.page.OpenPage
import tiller.phone.page.PrintersPage
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint

private val LOW = 480.dp
private val CRAMPED = 240.dp
private val WIDE = 600.dp
private const val MOST_FOR_THE_BANNER = 0.4f
private const val MOST_FOR_HEATERS = 0.45f

@Composable
fun Shell(desk: Desk, network: LocalNetwork) {
    val paint = LocalPaint.current
    val line = desk.line
    var isAtThePrinters by rememberSaveable { mutableStateOf(false) }

    Box(Modifier.fillMaxSize().background(paint.panel).windowInsetsPadding(WindowInsets.safeDrawing)) {
        when (line) {
            null -> Box(Modifier.fillMaxSize().background(paint.ground)) { if (!desk.isOpening) Alone(desk) }
            else ->
                key(line.saved.id) {
                    AtThePrinter(desk, line, network, isAtThePrinters) { isAtThePrinters = it }
                }
        }
    }
}

@Composable
private fun Alone(desk: Desk) {
    val overlays = remember { Overlays() }

    CompositionLocalProvider(LocalOverlays provides overlays) {
        PrintersPage(desk) {}
        OverlayHost(overlays)
    }
}

@Composable
private fun AtThePrinter(
    desk: Desk,
    line: Line,
    network: LocalNetwork,
    isAtThePrinters: Boolean,
    onPrinters: (Boolean) -> Unit,
) {
    val overlays = remember { Overlays() }
    val pages = rememberSaveableStateHolder()
    var page by rememberSaveable { mutableStateOf(PageHere.DASHBOARD) }
    var lastInTheBar by rememberSaveable { mutableStateOf(PageHere.DASHBOARD) }
    var isChoosingAPage by rememberSaveable { mutableStateOf(false) }
    val isTyping = WindowInsets.ime.getBottom(LocalDensity.current) > 0

    val pageBefore = backFrom(page, lastInTheBar)
    val openPage = { chosen: PageHere ->
        page = chosen
        isChoosingAPage = false

        if (chosen.isInTheBar) {
            lastInTheBar = chosen
        }
    }

    LaunchedEffect(desk.isAtTheFiles) {
        if (desk.isAtTheFiles) {
            onPrinters(false)
            openPage(PageHere.FILES)
            desk.hasShownTheFiles()
        }
    }

    BackHandler(isAtThePrinters) { onPrinters(false) }
    BackHandler(!isAtThePrinters && pageBefore != null) { pageBefore?.let(openPage) }

    BoxWithConstraints {
        val isLow = maxHeight < LOW
        val isCramped = maxHeight < CRAMPED
        val isWide = maxWidth >= WIDE
        val roomForTheBanner = maxHeight * MOST_FOR_THE_BANNER
        val roomForHeaters = maxHeight * MOST_FOR_HEATERS

        val shape =
            when {
                isTyping && isCramped -> HeaderShape.ONLY_THE_STOP
                isLow || isWide -> HeaderShape.LOW
                else -> HeaderShape.TALL
            }

        Frame(
            shape == HeaderShape.ONLY_THE_STOP,
            { Header(line, desk.kept.printers.size > 1, shape, roomForHeaters) { onPrinters(!isAtThePrinters) } },
        ) {
            CompositionLocalProvider(LocalOverlays provides overlays, LocalGoTo provides openPage) {
                Box(Modifier.fillMaxSize().background(LocalPaint.current.ground)) {
                    Column(if (overlays.layers.isEmpty()) Modifier else Modifier.clearAndSetSemantics {}) {
                        Column(Modifier.heightIn(max = roomForTheBanner).verticalScroll(rememberScrollState())) {
                            Banner(line, desk::signInAtCloudflare)
                            Aside(desk, line)
                        }
                        NetworkRefused(network)

                        Row(Modifier.weight(1f)) {
                            if (isWide && !isAtThePrinters) {
                                SideNavigation(page, openPage) { isChoosingAPage = true }
                            }

                            Column(Modifier.weight(1f)) {
                                if (
                                    showsByHandBar(
                                        line.showing.byHand != null,
                                        isAtThePrinters,
                                        line.showing.signIn.isAsked,
                                        page,
                                    )
                                ) {
                                    line.showing.byHand?.let { ByHandBar(it, { openPage(PageHere.BED_MESH) }) }
                                }

                                PageWithNotices(
                                    areNoticesAbove(isTyping, isAtThePrinters, page),
                                    Modifier.weight(1f),
                                    { Notices(line, isCramped = isCramped) },
                                ) {
                                    pages.SaveableStateProvider(if (isAtThePrinters) "printers" else page.slug) {
                                        if (isAtThePrinters) {
                                            PrintersPage(desk) { onPrinters(false) }
                                        } else {
                                            OpenPage(page, line, desk, isWide)
                                        }
                                    }
                                }
                            }
                        }

                        if (!isWide && !isAtThePrinters && !isTyping) {
                            BottomNavigation(page, openPage) { isChoosingAPage = true }
                        }
                    }

                    if (isChoosingAPage && !isAtThePrinters) {
                        MorePages(page, line, openPage, desk::signOutOfCloudflare) { isChoosingAPage = false }
                    }

                    OverlayHost(overlays)
                }

                Question(line.presses)
                SigningInSheet(desk)
                ReplacingQuestion(line)
                IntoWhichPrinter(desk)
                StoppingQuestion(desk)
            }
        }
    }
}
