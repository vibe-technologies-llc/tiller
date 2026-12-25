package tiller.phone.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import tiller.phone.R

val Inter = FontFamily(Font(R.font.inter_regular), Font(R.font.inter_semibold, FontWeight.SemiBold))

val Mono = FontFamily(Font(R.font.jetbrainsmono_regular), Font(R.font.jetbrainsmono_bold, FontWeight.Bold))

val Figures = TextStyle(fontFamily = Mono)

val Words =
    Typography().run {
        copy(
            titleLarge = titleLarge.copy(fontFamily = Inter, fontWeight = FontWeight.SemiBold),
            titleMedium = titleMedium.copy(fontFamily = Inter, fontWeight = FontWeight.SemiBold),
            titleSmall = titleSmall.copy(fontFamily = Inter, fontWeight = FontWeight.SemiBold),
            bodyLarge = bodyLarge.copy(fontFamily = Inter),
            bodyMedium = bodyMedium.copy(fontFamily = Inter),
            bodySmall = bodySmall.copy(fontFamily = Inter),
            labelLarge = labelLarge.copy(fontFamily = Inter),
            labelMedium = labelMedium.copy(fontFamily = Inter),
            labelSmall = labelSmall.copy(fontFamily = Inter),
        )
    }
