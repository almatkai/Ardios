package com.ardia.android.ui

import androidx.compose.animation.Animatable as ColorAnimatable
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.Surface
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.telemetry.Counted
import com.ardia.android.telemetry.NativeTelemetry
import com.ardia.mobile.Tab
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

enum class GlassPart { Spaces, Address, Plus }

sealed interface GlassPanel {
    val part: GlassPart

    data object Profiles : GlassPanel { override val part = GlassPart.Spaces }
    data object Spaces : GlassPanel { override val part = GlassPart.Spaces }
    data object Address : GlassPanel { override val part = GlassPart.Address }
    data object Tabs : GlassPanel { override val part = GlassPart.Address }
    data object Create : GlassPanel { override val part = GlassPart.Plus }
    data class EditSpace(val space: BarSpace?, override val part: GlassPart) : GlassPanel
    data class EditProfile(val profile: BarProfile?, override val part: GlassPart) : GlassPanel
    data class NewFolder(val tabId: String) : GlassPanel { override val part = GlassPart.Plus }
}

data class GlassRow(val rect: Rect, val run: () -> Unit)

data class Callout(val profile: BarProfile, val space: BarSpace?, val within: String? = null)

object SlideMath {
    private const val LEAST = 0.35f

    fun entry(carried: Float): Float = (1f - carried).coerceIn(LEAST, 1f)
}

object ReelMath {
    const val PITCH = 48f
    const val SLACK = 0.28f
    const val FLICK = 300f

    fun rubber(position: Float, count: Int): Float {
        val last = (count - 1).coerceAtLeast(0).toFloat()
        return when {
            position < 0f -> position * SLACK
            position > last -> last + (position - last) * SLACK
            else -> position
        }
    }

    fun landing(position: Float, from: Int, velocity: Float, travelled: Float, count: Int): Int {
        val near = position.roundToInt()
        val flicked = near == from && abs(velocity) > FLICK && velocity * travelled > 0f
        val to = if (flicked) near + (if (travelled < 0f) 1 else -1) else near
        return to.coerceIn(0, (count - 1).coerceAtLeast(0))
    }
}

@Stable
class ReelState(index: Int) {
    val position = Animatable(index.toFloat())
    var dragging by mutableStateOf(false)
    var from by mutableIntStateOf(index)

    fun lean(): Float = if (dragging) (position.value - from).coerceIn(-1f, 1f) else 0f
}

@Stable
class GlassBarState(private val scope: CoroutineScope) {
    var panel by mutableStateOf<GlassPanel?>(null)
        private set
    var held by mutableStateOf(false)
    var pull by mutableStateOf<Float?>(null)
        private set
    var pulling by mutableStateOf(false)
        private set
    internal val side = Animatable(0f)
    internal var pageTone by mutableStateOf<(() -> Color)?>(null)
    internal var stage by mutableStateOf<SideStage?>(null)
    internal var wideness by mutableStateOf<Float?>(null)
    internal var dock: SideDock? = null
    internal val sideDrag = SideDrag()
    internal var shelved by mutableStateOf<Int?>(0)
    val frames = mutableStateMapOf<GlassPart, Rect>()
    val rows = HashMap<String, GlassRow>()
    var hot by mutableStateOf<String?>(null)
    var callout by mutableStateOf<Callout?>(null)
        private set
    internal var spaceReel by mutableStateOf<ReelState?>(null)
    internal var profileReel by mutableStateOf<ReelState?>(null)
    internal var tones by mutableStateOf<List<Color>>(emptyList())
    internal val tone = ColorAnimatable(Color.Gray)
    internal val slide = Animatable(0f)
    private var let = 0f
    var arrival by mutableIntStateOf(0)
        private set
    var arriving: Tab? = null
        private set
    private var quieting: Job? = null

    internal val docked: SideDock? get() = dock?.takeIf { it.live }

    fun toggleTabs() {
        val side = docked ?: return open(GlassPanel.Tabs)
        if (side.full) side.collapse() else side.show()
    }

    fun open(next: GlassPanel) {
        docked?.takeIf { next == GlassPanel.Tabs }?.let { side ->
            close()
            if (!side.full) side.show()
            return
        }
        rows.clear()
        hot = null
        callout = null
        panel = next
        NativeTelemetry.count(Counted.BarPanelsOpened)
    }

    internal fun sideShare(): Float = (pull ?: side.value).coerceIn(0f, 1f)

    fun grab(share: Float) {
        pull = share
        pulling = true
    }

    fun pullTo(share: Float) {
        if (pulling) pull = share
    }

    fun letGo() {
        pulling = false
    }

    internal fun takePull(): Float? = pull.also { pull = null }

    fun staysOver(surface: Surface, covered: Boolean): Boolean = panel == GlassPanel.Tabs && surface != Surface.Deck && !covered

    fun close() {
        pulling = false
        panel = null
        held = false
        hot = null
    }

    fun rowAt(point: Offset): String? = rows.entries.firstOrNull { it.value.rect.contains(point) }?.key

    fun say(next: Callout) {
        quieting?.cancel()
        callout = next
    }

    fun hush() {
        quieting?.cancel()
        quieting = scope.launch {
            delay(620)
            callout = null
        }
    }

    fun toneNow(): Color {
        val reel = spaceReel
        if (reel == null || !reel.dragging || tones.size < 2) return pageTone?.invoke() ?: tone.value
        val at = reel.position.value.coerceIn(0f, tones.lastIndex.toFloat())
        val low = floor(at).toInt().coerceAtMost(tones.lastIndex - 1)
        return lerp(tones[low], tones[low + 1], at - low)
    }

    suspend fun settleTone(next: Color, still: Boolean) {
        if (still) tone.snapTo(next) else tone.animateTo(next, tween(120))
    }

    suspend fun holdTone() = tone.snapTo(toneNow())

    private fun arrive(tab: Tab?, down: Boolean, still: Boolean) {
        arriving = tab
        arrival += 1
        val carried = abs(let)
        let = 0f
        if (!still) slideFrom((if (down) 1f else -1f) * SlideMath.entry(carried))
    }

    private fun slideFrom(share: Float) {
        scope.launch(start = CoroutineStart.UNDISPATCHED) {
            slide.snapTo(share)
            slide.animateTo(0f, tween(130, easing = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)))
        }
    }

    internal fun release(lean: Float, commits: Boolean, still: Boolean) {
        let = if (commits) lean else 0f
        if (!commits && !still && lean != 0f) slideFrom(-lean)
    }

    private fun lean(): Float = spaceReel?.lean()?.takeIf { it != 0f } ?: profileReel?.lean() ?: 0f

    fun goTo(browser: Browser, space: BarSpace, down: Boolean, still: Boolean, profileChange: Boolean) {
        browser.pictureShownTab()
        if (space.id == Incognito.ID) {
            arrive(browser.goIncognito(), down, still)
            return
        }
        NativeTelemetry.countPublic(if (profileChange) Counted.ProfilesSwitched else Counted.SpacesSwitched, browser.incognito.value)
        arrive(browser.goToSpace(space.id), down, still)
    }

    fun showProfile(browser: Browser, place: BarSpace, profileId: String, down: Boolean, still: Boolean) {
        if (profileId == Incognito.ID) {
            goTo(browser, Incognito.space, down, still, profileChange = true)
            return
        }
        browser.pictureShownTab()
        NativeTelemetry.countPublic(Counted.ProfilesSwitched, browser.incognito.value)
        arrive(browser.showProfile(if (place.id == Incognito.ID) browser.spaces.current else place, profileId), down, still)
    }

    private fun away(): Float = slide.value - lean()

    internal fun Modifier.slid(distance: Dp = 32.dp, ground: () -> Color? = { null }): Modifier = drawBehind {
        if (away() != 0f) ground()?.let(::drawRect)
    }.graphicsLayer {
        val away = away()
        if (away != 0f) translationY = away * distance.toPx()
    }
}

@Composable
fun rememberGlassBarState(): GlassBarState {
    val scope = rememberCoroutineScope()
    return remember(scope) { GlassBarState(scope) }
}

val LocalGlassBar = staticCompositionLocalOf<GlassBarState> { error("no glass bar") }
