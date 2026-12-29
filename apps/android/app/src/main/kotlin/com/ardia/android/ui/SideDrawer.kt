package com.ardia.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.theme.GlassInk
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion

internal object SideDrawerSize {
    val widest = 320.dp
    val corner = 24.dp
    val shadow = 24.dp
    val edge = 12.dp
    val button = 13.dp
    const val SHARE = 0.52f
    const val SHELF = 200f
    const val HANDS = 600
    const val PARALLAX = 0.28f
    const val VEIL = 0.08f
}

data class SideStage(val pane: Float, val card: Rect, val tiles: Rect, val trim: Float, val onRight: Boolean = false, val screen: Float = 0f, val resizes: Boolean = false) {
    val outward: Float get() = if (onRight) 1f else -1f

    companion object {
        fun of(screen: Size, top: Float, bottom: Float, far: Float, density: Float, onRight: Boolean = false, share: Float = SideDrawerSize.SHARE, shelf: Float = SideDrawerSize.SHELF): SideStage {
            fun px(size: Dp) = size.value * density
            val edge = px(SideDrawerSize.edge)
            val pane = minOf(screen.width * share, px(SideDrawerSize.widest))
            val end = screen.width - far - edge
            val foot = screen.height - bottom - edge
            val tilesTop = foot - shelf * density
            fun placed(top: Float, bottom: Float) = if (onRight) Rect(screen.width - end, top, screen.width - pane, bottom) else Rect(pane, top, end, bottom)
            return SideStage(pane, placed(top + edge, tilesTop - edge), placed(tilesTop, foot), top, onRight, screen.width, screen.width < SideDrawerSize.HANDS * density)
        }
    }

    fun poseAt(share: Float, screen: Size): SidePose {
        val rest = maxOf(card.width / screen.width, card.height / (screen.height - trim))
        val scale = 1f + (rest - 1f) * share
        val frame = Rect(card.left * share, card.top * share, screen.width + (card.right - screen.width) * share, screen.height + (card.bottom - screen.height) * share)
        return SidePose(scale, frame, trim * share)
    }
}

data class SidePose(val scale: Float, val frame: Rect, val trim: Float) {
    val window: Rect get() = Rect(0f, trim, frame.width / scale, trim + frame.height / scale)
}

internal class CardShape(private val window: Rect, private val corner: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        Outline.Rounded(RoundRect(window, CornerRadius(corner)))
}

internal fun Modifier.besideDrawer(state: GlassBarState, ground: Color): Modifier = this
    .graphicsLayer {
        val share = state.sideShare()
        val stage = state.stage
        if (share <= 0f || stage == null || size.width <= 0f) return@graphicsLayer
        val pose = stage.poseAt(share, size)
        transformOrigin = TransformOrigin(0f, 0f)
        scaleX = pose.scale
        scaleY = pose.scale
        translationX = pose.frame.left
        translationY = pose.frame.top - pose.trim * pose.scale
        shape = CardShape(pose.window, SideDrawerSize.corner.toPx() * share / pose.scale)
        clip = true
    }
    .drawBehind { if (state.sideShare() > 0f) drawRect(ground) }

@Composable
internal fun SideDrawer(browser: Browser, state: GlassBarState) {
    val dark = glassDark()
    val still = LocalReduceMotion.current
    val open = state.panel == GlassPanel.Tabs
    val density = LocalDensity.current
    val values by browser.store.settingValues.collectAsState()
    val onRight = SidebarSide.of(values) == SidebarSide.Right
    val shown by remember(state) { derivedStateOf { state.panel == GlassPanel.Tabs || state.sideShare() > 0f } }
    LaunchedEffect(open, state.pulling) {
        if (state.pulling) return@LaunchedEffect
        state.pull?.let { state.side.snapTo(it.coerceIn(0f, 1f)) }
        state.takePull()
        val goal = if (open) 1f else 0f
        if (still) state.side.snapTo(goal) else state.side.animateTo(goal, if (open) spring(Spring.DampingRatioNoBouncy, 420f) else tween(220, easing = EmphasizedDecelerate))
    }
    BackHandler(enabled = open) { state.close() }
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        val insets = WindowInsets.systemBars.union(WindowInsets.displayCutout)
        val screen = Size(constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat())
        val direction = LocalLayoutDirection.current
        val far = if (onRight) insets.getLeft(density, direction) else insets.getRight(density, direction)
        fun staged(shelf: Float) = SideStage.of(screen, insets.getTop(density).toFloat(), insets.getBottom(density).toFloat(), far.toFloat(), density.density, onRight, state.wideness ?: SidebarWidth.share(values), shelf)
        val wanted = ShelfSize.height(state.shelved, staged(0f).tiles.width / density.density, screen.height / density.density)
        val settled by remember(state) { derivedStateOf { state.sideShare() >= 1f && state.wideness == null } }
        val shelf by animateFloatAsState(wanted, if (settled && !still) tween(220, easing = EmphasizedDecelerate) else snap(), label = "shelf")
        val stage = staged(shelf)
        SideEffect { state.stage = stage }
        if (!shown) return@BoxWithConstraints
        Box(Modifier.fillMaxSize().drawBehind { drawRect(GlassInk.fill(state.toneNow(), dark, panel = true).copy(alpha = 1f)) }) {
            Box(
                Modifier
                    .align(if (onRight) AbsoluteAlignment.TopRight else AbsoluteAlignment.TopLeft)
                    .width(with(density) { stage.pane.toDp() })
                    .fillMaxHeight()
                    .graphicsLayer {
                        val share = state.sideShare()
                        translationX = stage.outward * (1f - share) * SideDrawerSize.PARALLAX * size.width
                        alpha = (0.3f + share).coerceAtMost(1f)
                    }
                    .semantics {
                        paneTitle = "Tabs"
                        dismiss { state.close(); true }
                    },
            ) { TabsPanel(browser, state, dark, onRight, null) }
            Box(
                Modifier
                    .size(with(density) { stage.card.size.toDpSize() })
                    .graphicsLayer {
                        val frame = stage.poseAt(state.sideShare(), screen).frame
                        transformOrigin = TransformOrigin(0f, 0f)
                        scaleX = frame.width / size.width
                        scaleY = frame.height / size.height
                        translationX = frame.left
                        translationY = frame.top
                        alpha = state.sideShare()
                    }
                    .dropShadow(Corners.of(SideDrawerSize.corner), Shadow(radius = SideDrawerSize.shadow, color = GlassInk.shadow, offset = DpOffset(0.dp, 6.dp))),
            )
        }
    }
}

@Composable
internal fun SideVeil(state: GlassBarState) {
    if (state.panel != GlassPanel.Tabs) return
    val density = LocalDensity.current.density
    Box(
        Modifier
            .fillMaxSize()
            .drawBehind { drawRect(Color.Black, alpha = SideDrawerSize.VEIL * state.sideShare()) }
            .pointerInput(state) { detectTapGestures { state.close() } }
            .pointerInput(state) {
                val tracker = VelocityTracker()
                var back = 0f
                fun outward() = state.stage?.outward ?: -1f
                fun settle(velocity: Float) = if (PanelPullMath.closes(back, velocity, density)) state.close() else state.letGo()
                detectHorizontalDragGestures(
                    onDragStart = {
                        tracker.resetTracking()
                        back = 0f
                        state.grab(1f)
                    },
                    onDragCancel = { settle(0f) },
                    onDragEnd = { settle(outward() * tracker.calculateVelocity().x) },
                ) { change, dx ->
                    change.consume()
                    back = (back + outward() * dx).coerceAtLeast(0f)
                    tracker.addPosition(change.uptimeMillis, change.position.copy(x = change.position.x + state.sideShare() * (state.stage?.card?.left ?: 0f)))
                    state.pullTo(1f - back / (state.stage?.pane ?: 1f).coerceAtLeast(1f))
                }
            }
            .semantics {
                contentDescription = "Close"
                onClick { state.close(); true }
            },
    )
}
