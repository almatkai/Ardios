package com.ardia.android.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.ScaleFactor
import androidx.compose.ui.unit.Dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.parseTone
import com.ardia.mobile.Tab
import kotlin.math.max

internal object PageScale : ContentScale {
    private const val NEARLY_FULL = 0.8f

    override fun computeScaleFactor(srcSize: Size, dstSize: Size): ScaleFactor {
        val across = dstSize.width / srcSize.width
        val down = dstSize.height / srcSize.height
        val scale = if (srcSize.height * across >= dstSize.height * NEARLY_FULL) across else max(across, down)
        return ScaleFactor(scale, scale)
    }
}

@Composable
internal fun PagePicture(picture: ImageBitmap, modifier: Modifier = Modifier) {
    Image(bitmap = picture, contentDescription = null, contentScale = PageScale, alignment = Alignment.TopCenter, modifier = modifier)
}

internal object MenuGlide {
    fun landedHeight(window: Float, status: Float, navigation: Float, barRoom: Float): Float = window - status - navigation - barRoom

    fun cut(source: Size, box: Size, span: Float): Float {
        if (span <= 0f || source.width <= 0f || box.width <= 0f) return 0f
        val across = box.width / source.width
        if (PageScale.computeScaleFactor(source, box).scaleX != across) return 0f
        return (source.height * across - span * box.width).coerceAtLeast(0f)
    }

    fun drop(source: Size, box: Size, landed: Float, most: Float): Float =
        if (source.width <= 0f) 0f else (landed - source.height * box.width / source.width).coerceIn(-most, most)
}

@Composable
internal fun GlidingPagePicture(browser: Browser, tab: Tab, picture: ImageBitmap, window: () -> Float, playerRoom: Dp, share: () -> Float, modifier: Modifier = Modifier) {
    val page = browser.pageOf(tab.id)?.state?.collectAsState()?.value
    val span = page?.takeIf { it.hasBottomBar }?.bottomBarSpan ?: 0f
    val folded by browser.barCollapsed.collectAsState()
    val floor = pageFloor(browser, tab)
    val status = WindowInsets.statusBars
    val navigation = WindowInsets.navigationBars
    PagePicture(
        picture,
        modifier.drawWithContent {
            val source = Size(picture.width.toFloat(), picture.height.toFloat())
            val slim = (Bar.pillHeight + Bar.slimInset * 2).toPx()
            val wide = (Bar.height + Bar.inset * 2 + playerRoom).toPx()
            val landed = MenuGlide.landedHeight(window(), status.getTop(this).toFloat(), navigation.getBottom(this).toFloat(), if (folded) slim else wide)
            val cut = MenuGlide.cut(source, size, span)
            val drop = if (cut > 0f) MenuGlide.drop(source, size, landed, wide - slim) * share().coerceIn(0f, 1f) else 0f
            if (drop == 0f) {
                drawContent()
            } else {
                if (drop > 0f) floor?.let { drawRect(it, topLeft = Offset(0f, cut), size = Size(size.width, drop)) }
                clipRect(bottom = minOf(cut, cut + drop)) { this@drawWithContent.drawContent() }
                translate(top = drop) { clipRect(top = cut) { this@drawWithContent.drawContent() } }
            }
        },
    )
}

@Composable
internal fun pageFloor(browser: Browser, tab: Tab): Color? {
    val live = browser.pageOf(tab.id)?.state?.collectAsState()?.value
    return live?.trayBackground()?.let { Color(it) } ?: parseTone(tab.themeColor)?.let { Color(it) }
}
