package org.quitlock

import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.AdaptiveIconDrawable
import android.graphics.drawable.Drawable
import dev.t342.tracemark.atMostEvery
import dev.t342.tracemark.logger
import org.quitlock.core.AppsReply
import java.io.ByteArrayOutputStream
import kotlin.time.Duration.Companion.minutes

/** The developer log (docs/src/dev/debugging.md): an icon that could not be drawn, never whose. */
private val trace = logger("AppIcons")

/**
 * Other apps' icons as square pictures, for a list where all have the same
 * corners whatever shape the phone's home screen gives them.
 */
internal object AppIcons {
    /** The icon of [packageName], [size] pixels square, or null if it cannot be had: the list then shows a letter. */
    fun picture(context: Context, packageName: String, size: Int): Bitmap? = try {
        square(context.packageManager.getApplicationIcon(packageName), size)
    } catch (e: PackageManager.NameNotFoundException) {
        null
    } catch (e: RuntimeException) {
        // The drawing is the other app's, so anything can be wrong with it. Only
        // the kind of error is logged: its message can say which app it was.
        trace.atMostEvery(1.minutes, "icon")?.warn("an app's icon could not be drawn", "error" to e.javaClass.name, "then" to "its first letter is shown")
        null
    }

    /** The icons of [names] as PNGs for a computer ([AppsReply]), without those that cannot be had. */
    fun pngs(context: Context, names: List<String>): Map<String, ByteArray> = names.mapNotNull { name ->
        val picture = picture(context, name, AppsReply.ICON_PIXELS) ?: return@mapNotNull null
        name to ByteArrayOutputStream().also { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }.toMap()

    /** [icon] as a picture without corners of its own, [size] pixels square. */
    fun square(icon: Drawable, size: Int): Bitmap {
        val picture = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(picture)
        if (icon is AdaptiveIconDrawable) {
            // Its layers are half as large again as what is meant to show.
            val over = size / 4
            for (layer in listOf(icon.background, icon.foreground)) {
                layer?.setBounds(-over, -over, size + over, size + over)
                layer?.draw(canvas)
            }
        } else {
            icon.setBounds(0, 0, size, size)
            icon.draw(canvas)
        }
        return picture
    }
}
