package tiller.phone.part

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import tiller.phone.R

@Composable
fun Glyph(
    @DrawableRes icon: Int,
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
    tint: Color = LocalContentColor.current,
) {
    Icon(painterResource(icon), contentDescription = null, modifier.size(size), tint)
}

@DrawableRes
fun iconOfTrouble(name: String): Int =
    when (name) {
        "unplugged" -> R.drawable.icon_unplugged
        "waiting" -> R.drawable.icon_waiting
        "restart" -> R.drawable.icon_restart
        "key" -> R.drawable.icon_key
        else -> R.drawable.icon_warning
    }
