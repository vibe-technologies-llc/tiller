package tiller.phone.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.unit.dp

private val Corners =
    Shapes(
        extraSmall = RoundedCornerShape(4.dp),
        small = RoundedCornerShape(6.dp),
        medium = RoundedCornerShape(8.dp),
        large = RoundedCornerShape(8.dp),
        extraLarge = RoundedCornerShape(8.dp),
    )

@Composable
fun TillerTheme(paint: Paint, content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = schemeOf(paint), shapes = Corners, typography = Words) {
        CompositionLocalProvider(
            LocalPaint provides paint,
            LocalContentColor provides paint.text,
            LocalTextStyle provides Words.bodyMedium,
            content = content,
        )
    }
}

private fun schemeOf(paint: Paint): ColorScheme {
    val usual = if (paint.isDark) darkColorScheme() else lightColorScheme()

    return usual.copy(
        primary = paint.accent,
        onPrimary = paint.accentInk,
        secondaryContainer = paint.raised,
        onSecondaryContainer = paint.accent,
        background = paint.ground,
        onBackground = paint.text,
        surface = paint.panel,
        onSurface = paint.text,
        surfaceVariant = paint.raised,
        onSurfaceVariant = paint.muted,
        surfaceContainer = paint.panel,
        surfaceContainerHigh = paint.raised,
        surfaceContainerHighest = paint.raised,
        outline = paint.muted,
        outlineVariant = paint.border,
        error = paint.danger,
        onError = paint.ground,
    )
}
