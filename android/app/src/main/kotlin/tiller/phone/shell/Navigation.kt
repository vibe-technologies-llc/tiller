package tiller.phone.shell

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.sp
import androidx.compose.material3.LocalTextStyle
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import tiller.phone.R
import tiller.phone.part.Glyph
import tiller.phone.part.Look
import tiller.phone.part.PressButton
import tiller.phone.part.Quiet
import tiller.phone.printer.Line
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.pages

private const val LARGEST_TITLE = 1.3f
private val SMALLEST_TITLE = 6.sp

enum class PageHere(val slug: String, @param:DrawableRes val icon: Int, val isInTheBar: Boolean = false) {
    DASHBOARD("dashboard", R.drawable.icon_dashboard, isInTheBar = true),
    FILES("files", R.drawable.icon_files, isInTheBar = true),
    CONSOLE("console", R.drawable.icon_console, isInTheBar = true),
    CAMERAS("cameras", R.drawable.icon_cameras, isInTheBar = true),
    QUEUE("queue", R.drawable.icon_queue),
    HISTORY("history", R.drawable.icon_history),
    BED_MESH("bed-mesh", R.drawable.icon_bed_mesh),
    VIEWER("viewer", R.drawable.icon_viewer),
    TIMELAPSE("timelapse", R.drawable.icon_timelapse),
    LIGHTS("lights", R.drawable.icon_settings),
    MACHINE("machine", R.drawable.icon_machine),
    SETTINGS("settings", R.drawable.icon_settings),
}

fun backFrom(open: PageHere, lastInTheBar: PageHere): PageHere? =
    when {
        !open.isInTheBar -> lastInTheBar
        open != PageHere.DASHBOARD -> PageHere.DASHBOARD
        else -> null
    }

val LocalGoTo = staticCompositionLocalOf<(PageHere) -> Unit> { error("no shell around") }

val titlesOfPages: List<Pair<PageHere, String>> by lazy {
    pages().mapNotNull { page -> PageHere.entries.find { it.slug == page.slug }?.let { it to page.title } }
}

@Composable
fun BottomNavigation(open: PageHere, onOpen: (PageHere) -> Unit, onMore: () -> Unit) {
    val paint = LocalPaint.current
    val colors =
        NavigationBarItemDefaults.colors(
            selectedIconColor = paint.accent,
            selectedTextColor = paint.accent,
            indicatorColor = paint.raised,
            unselectedIconColor = paint.muted,
            unselectedTextColor = paint.muted,
        )

    NavigationBar(containerColor = paint.panel, windowInsets = WindowInsets()) {
        titlesInTheBar().forEach { (page, title) ->
            NavigationBarItem(
                selected = page == open,
                onClick = { onOpen(page) },
                icon = { Glyph(page.icon) },
                label = { Title(title) },
                colors = colors,
            )
        }
        NavigationBarItem(
            selected = !open.isInTheBar,
            onClick = onMore,
            icon = { Glyph(R.drawable.icon_more) },
            label = { Title(stringResource(R.string.more_pages)) },
            colors = colors,
        )
    }
}

@Composable
fun SideNavigation(open: PageHere, onOpen: (PageHere) -> Unit, onMore: () -> Unit) {
    val paint = LocalPaint.current
    val colors =
        NavigationRailItemDefaults.colors(
            selectedIconColor = paint.accent,
            selectedTextColor = paint.accent,
            indicatorColor = paint.raised,
            unselectedIconColor = paint.muted,
            unselectedTextColor = paint.muted,
        )

    NavigationRail(containerColor = paint.panel, windowInsets = WindowInsets()) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            titlesInTheBar().forEach { (page, title) ->
                NavigationRailItem(
                    selected = page == open,
                    onClick = { onOpen(page) },
                    icon = { Glyph(page.icon) },
                    label = { Title(title) },
                    colors = colors,
                )
            }
        }
        NavigationRailItem(
            selected = !open.isInTheBar,
            onClick = onMore,
            icon = { Glyph(R.drawable.icon_more) },
            label = { Title(stringResource(R.string.more_pages)) },
            colors = colors,
        )
    }
}

@Composable
fun MorePages(
    open: PageHere,
    line: Line,
    onOpen: (PageHere) -> Unit,
    onSignOutOfCloudflare: () -> Unit,
    onDismiss: () -> Unit,
) {
    val paint = LocalPaint.current
    var isSigningOut by remember { mutableStateOf(false) }
    var isSigningOutOfCloudflare by remember { mutableStateOf(false) }

    Sheet(stringResource(R.string.more_pages), onDismiss) {
        line.showing.signIn.signedInWords?.let { Quiet(it) }
        line.showing.signIn.signOut?.let { signOut ->
            if (isSigningOut) {
                Asking(
                    signOut.title,
                    signOut.consequence,
                    signOut.yes,
                    signOut.no,
                    onYes = {
                        line.ask { line.printer.signOut() }
                        onDismiss()
                    },
                    onNo = { isSigningOut = false },
                )
            } else {
                PressButton(signOut.yes, { isSigningOut = true }, look = Look.DANGER)
            }
        }
        line.showing.standing.signOutOfCloudflare?.let { signOut ->
            if (isSigningOutOfCloudflare) {
                Asking(
                    signOut.title,
                    signOut.consequence,
                    signOut.yes,
                    signOut.no,
                    onYes = {
                        onSignOutOfCloudflare()
                        onDismiss()
                    },
                    onNo = { isSigningOutOfCloudflare = false },
                )
            } else {
                PressButton(signOut.yes, { isSigningOutOfCloudflare = true }, look = Look.DANGER)
            }
        }
        titlesOfPages
            .filterNot { (page, _) -> page.isInTheBar }
            .filter { (page, _) -> page == open || line.showing.pages.any { it.slug == page.slug } }
            .forEach { (page, title) ->
                Row(
                    Modifier.fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .selectable(page == open, role = Role.Tab) { onOpen(page) },
                    Arrangement.spacedBy(12.dp),
                    Alignment.CenterVertically,
                ) {
                    Glyph(page.icon, tint = if (page == open) paint.accent else paint.muted)
                    Text(title, color = if (page == open) paint.accent else paint.text)
                }
            }
    }
}

private fun titlesInTheBar() = titlesOfPages.filter { (page, _) -> page.isInTheBar }

@Composable
private fun Title(title: String) {
    val density = LocalDensity.current
    val asLargeAsFits = Density(density.density, density.fontScale.coerceAtMost(LARGEST_TITLE))

    CompositionLocalProvider(LocalDensity provides asLargeAsFits) {
        val asSetInTheBar = LocalTextStyle.current.fontSize

        Text(
            title,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            autoSize = TextAutoSize.StepBased(minFontSize = SMALLEST_TITLE, maxFontSize = asSetInTheBar),
        )
    }
}
