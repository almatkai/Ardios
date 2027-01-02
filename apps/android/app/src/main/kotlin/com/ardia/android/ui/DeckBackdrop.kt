package com.ardia.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import android.graphics.Bitmap
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.IntSize
import com.ardia.android.browse.Browser
import com.ardia.android.theme.GlassInk
import com.ardia.design.LocalArdiaDarkTheme
import com.ardia.mobile.Tab
import kotlin.math.abs
import kotlin.math.floor
import kotlinx.coroutines.launch

internal object SoftPicture {
    const val WIDE = 18
    const val TALL = 38
    private const val RADIUS = 4
    private const val PASSES = 3

    fun of(picture: ImageBitmap): ImageBitmap {
        val whole = picture.asAndroidBitmap().let { if (it.config == Bitmap.Config.HARDWARE) it.copy(Bitmap.Config.ARGB_8888, false) else it }
        val small = Bitmap.createScaledBitmap(Bitmap.createScaledBitmap(whole, WIDE * 4, TALL * 4, true), WIDE, TALL, true)
        val pixels = IntArray(WIDE * TALL)
        small.getPixels(pixels, 0, WIDE, 0, 0, WIDE, TALL)
        return Bitmap.createBitmap(blurred(pixels, WIDE, TALL), WIDE, TALL, Bitmap.Config.ARGB_8888).asImageBitmap()
    }

    fun blurred(pixels: IntArray, wide: Int, tall: Int): IntArray {
        var from = pixels
        repeat(PASSES) { from = pass(pass(from, wide, tall, 1, 0), wide, tall, 0, 1) }
        return from
    }

    private fun pass(from: IntArray, wide: Int, tall: Int, dx: Int, dy: Int): IntArray = IntArray(from.size) { at ->
        val x = at % wide
        val y = at / wide
        var red = 0
        var green = 0
        var blue = 0
        for (step in -RADIUS..RADIUS) {
            val color = from[(y + step * dy).coerceIn(0, tall - 1) * wide + (x + step * dx).coerceIn(0, wide - 1)]
            red += color shr 16 and 0xFF
            green += color shr 8 and 0xFF
            blue += color and 0xFF
        }
        val count = RADIUS * 2 + 1
        (0xFF shl 24) or (red / count shl 16) or (green / count shl 8) or (blue / count)
    }
}

@Stable
private class BackdropShade(image: ImageBitmap, settled: Boolean) {
    var image by mutableStateOf(image)
        private set
    var before by mutableStateOf<ImageBitmap?>(null)
        private set
    val share = Animatable(if (settled) 1f else 0f)

    suspend fun become(next: ImageBitmap) {
        if (next !== image) {
            share.snapTo(0f)
            before = image
            image = next
        }
        share.animateTo(1f, BrowserMotion.fade.spec())
        before = null
    }
}

@Composable
internal fun DeckBackdrop(browser: Browser, tabs: List<Tab>, incognito: Boolean, scroll: () -> Float, pictureRevision: Long) {
    val veil = GlassInk.veil(LocalArdiaDarkTheme.current)
    val scope = rememberCoroutineScope()
    val shades = remember { mutableStateMapOf<String, BackdropShade>() }
    LaunchedEffect(tabs, pictureRevision) {
        val fresh = mutableSetOf<String>()
        snapshotFlow { floor(scroll()).toInt() }.collect { near ->
            (near - 1..near + 2).mapNotNull(tabs::getOrNull).filter { it.id !in fresh }.forEach { tab ->
                val held = browser.pictures.softened(tab.id)
                val image = browser.pictures.soften(tab.id, tab.snapshotFile) ?: return@forEach
                fresh += tab.id
                val shade = shades.getOrPut(tab.id) { BackdropShade(held ?: image, settled = held != null) }
                scope.launch { shade.become(image) }
            }
        }
    }
    Box(Modifier.fillMaxSize()) {
        if (incognito) Box(Modifier.fillMaxSize().background(GlassInk.deep)) else GlassGround()
        Box(
            Modifier.fillMaxSize().drawBehind {
                val at = scroll()
                val near = floor(at).toInt()
                val whole = IntSize(size.width.toInt() + 1, size.height.toInt() + 1)
                fun paint(picture: ImageBitmap, share: Float) = drawImage(picture, dstSize = whole, alpha = share, filterQuality = FilterQuality.High)
                listOf(near, near + 1).forEach { index ->
                    val tab = tabs.getOrNull(index) ?: return@forEach
                    val share = if (index == near) 1f else (1f - abs(index - at)).coerceIn(0f, 1f)
                    val shade = shades[tab.id]
                    if (shade == null) {
                        browser.pictures.softened(tab.id)?.let { paint(it, share) }
                    } else {
                        shade.before?.let { paint(it, share) }
                        paint(shade.image, share * shade.share.value)
                    }
                }
                drawRect(veil)
            },
        )
    }
}
