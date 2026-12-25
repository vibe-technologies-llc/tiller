package tiller.phone

import android.content.Intent
import android.net.Uri

fun arrivedWith(intent: Intent): Arrived? {
    if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) {
        return null
    }

    val isForPrinting = intent.action == Intent.ACTION_VIEW
    val isSent = intent.action == Intent.ACTION_SEND || intent.action == Intent.ACTION_SEND_MULTIPLE

    if (!isForPrinting && !isSent) {
        return null
    }

    val files: List<Uri> =
        if (isForPrinting) {
            listOfNotNull(intent.data)
        } else {
            val carried = intent.clipData ?: return null

            (0 until carried.itemCount).mapNotNull { carried.getItemAt(it).uri }
        }

    return files.takeIf { it.isNotEmpty() }?.let { Arrived(it, isForPrinting) }
}
