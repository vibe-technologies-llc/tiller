package tiller.phone.part

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.PersistableBundle

private const val SENSITIVE = "android.content.extra.IS_SENSITIVE"

fun copySecret(context: Context, label: String, secret: String): Boolean {
    val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return false
    val clip = ClipData.newPlainText(label, secret)

    clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
    clipboard.setPrimaryClip(clip)
    return true
}
