package tiller.phone.shell

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import tiller.phone.R
import tiller.phone.part.Glyph
import tiller.phone.theme.LocalPaint
import uniffi.tiller_mobile.pages

private const val LARGEST_TITLE = 1.3f

enum class PageHere(val slug: String, @param:DrawableRes val icon: Int) {
    DASHBOARD("dashboard", R.drawable.icon_dashboard),
    FILES("files", R.drawable.icon_files),
    CONSOLE("console", R.drawable.icon_console),
    CAMERAS("cameras", R.drawable.icon_cameras),
}

val titlesOfPages: List<Pair<PageHere, String>> by lazy {
    pages().mapNotNull { page -> PageHere.entries.find { it.slug == page.slug }?.let { it to page.title } }
}

@Composable
fun BottomNavigation(open: PageHere, onOpen: (PageHere) -> Unit) {
    val paint = LocalPaint.current

    NavigationBar(containerColor = paint.panel, windowInsets = WindowInsets()) {
        titlesOfPages.forEach { (page, title) ->
            NavigationBarItem(
                selected = page == open,
                onClick = { onOpen(page) },
                icon = { Glyph(page.icon) },
                label = { Title(title) },
                colors =
                    NavigationBarItemDefaults.colors(
                        selectedIconColor = paint.accent,
                        selectedTextColor = paint.accent,
                        indicatorColor = paint.raised,
                        unselectedIconColor = paint.muted,
                        unselectedTextColor = paint.muted,
                    ),
            )
        }
    }
}

@Composable
fun SideNavigation(open: PageHere, onOpen: (PageHere) -> Unit) {
    val paint = LocalPaint.current

    NavigationRail(containerColor = paint.panel, windowInsets = WindowInsets()) {
        titlesOfPages.forEach { (page, title) ->
            NavigationRailItem(
                selected = page == open,
                onClick = { onOpen(page) },
                icon = { Glyph(page.icon) },
                label = { Title(title) },
                colors =
                    NavigationRailItemDefaults.colors(
                        selectedIconColor = paint.accent,
                        selectedTextColor = paint.accent,
                        indicatorColor = paint.raised,
                        unselectedIconColor = paint.muted,
                        unselectedTextColor = paint.muted,
                    ),
            )
        }
    }
}

@Composable
private fun Title(title: String) {
    val density = LocalDensity.current
    val asLargeAsFits = Density(density.density, density.fontScale.coerceAtMost(LARGEST_TITLE))

    CompositionLocalProvider(LocalDensity provides asLargeAsFits) {
        Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
