package tiller.phone.picture

import android.annotation.SuppressLint
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.nio.ByteBuffer
import uniffi.tiller_mobile.ShownCameraPicture
import uniffi.tiller_mobile.pictureLimits

class Frames {
    private val limits = pictureLimits()
    private var onScreen: Bitmap? = null
    private var spare: Bitmap? = null

    fun developed(picture: ShownCameraPicture, largestSide: Int): Bitmap? =
        when (picture) {
            is ShownCameraPicture.Jpeg -> decoded(picture.bytes, largestSide)
            is ShownCameraPicture.Pixels -> filled(picture)
        }

    fun isOnScreen(shown: Bitmap) {
        spare = onScreen
        onScreen = shown
    }

    @SuppressLint("UseKtx")
    private fun filled(picture: ShownCameraPicture.Pixels): Bitmap {
        val width = picture.width.toInt()
        val height = picture.height.toInt()
        val kept = spare?.takeIf { it.width == width && it.height == height && it.config == Bitmap.Config.ARGB_8888 }
        val bitmap = kept ?: Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)

        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(picture.rgba))

        return bitmap
    }

    private fun decoded(bytes: ByteArray, largestSide: Int): Bitmap? {
        val measured = BitmapFactory.Options().apply { inJustDecodeBounds = true }

        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, measured)

        val longest = limits.longestSide.toInt()

        if (measured.outWidth !in 1..longest || measured.outHeight !in 1..longest) {
            return null
        }

        val options =
            BitmapFactory.Options().apply {
                inMutable = true
                inSampleSize = sampleFor(maxOf(measured.outWidth, measured.outHeight), largestSide)
                inBitmap = spare
            }

        return try {
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
        } catch (_: IllegalArgumentException) {
            options.inBitmap = null
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
        }
    }
}

fun sampleFor(longest: Int, largestSide: Int): Int {
    var sample = 1

    while (longest / (sample * 2) >= largestSide && largestSide > 0) {
        sample *= 2
    }

    return sample
}
