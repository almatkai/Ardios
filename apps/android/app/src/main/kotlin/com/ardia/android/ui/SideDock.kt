package com.ardia.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.theme.GlassInk
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import kotlin.math.abs
import kotlin.math.roundToInt

object DockSize {
    const val HIDDEN = 0f
    const val RAIL = 64f
    const val LEAST = 210f
    const val REGULAR = 300f
    const val HALF = -1f
    const val GAP = 12f
    const val GRIP = 24f
    const val HANDLE = 120f
    const val RAIL_UNDER = 150f
    private const val HIDDEN_UNDER = 32f
    private const val HINGE_PULL = 26f
    private const val MOST = 0.68f
    private const val WIDE_WINDOW = 600f
    private const val TALL_WINDOW = 480f
    private const val GAP_SHARE = 0.2f

    fun docks(width: Float, height: Float): Boolean = width >= WIDE_WINDOW && height >= TALL_WINDOW

    fun most(window: Float): Float = window * MOST

    fun widthOf(choice: Float, window: Float): Float = when {
        choice == HALF -> window / 2
        choice <= RAIL -> choice
        else -> fit(choice, window)
    }

    fun landing(width: Float, window: Float): Float = when {
        width < HIDDEN_UNDER -> HIDDEN
        width < RAIL_UNDER -> RAIL
        abs(width - window / 2) < HINGE_PULL -> HALF
        else -> fit(width, window).roundToInt().toFloat()
    }

    fun gapBeside(width: Float): Float = minOf(GAP, width * GAP_SHARE)

    private fun fit(width: Float, window: Float): Float {
        val most = most(window).coerceAtLeast(0f)
        return width.coerceIn(minOf(LEAST, most), most)
    }
}

@Stable
class SideDock(first: Float, private val keep: (Float) -> Unit) {
    var live by mutableStateOf(false)
        internal set
    var choice by mutableFloatStateOf(first)
        private set
    var held by mutableStateOf(false)
        private set
    internal var window by mutableFloatStateOf(0f)
    internal val width = Animatable(0f)
    private var dragged by mutableFloatStateOf(0f)
    private var wide = first.takeIf(::isWide) ?: DockSize.REGULAR

    val full: Boolean get() = isWide(choice)

    fun shown(): Float = when {
        !live -> 0f
        held -> dragged
        else -> width.value
    }

    fun goal(): Float = DockSize.widthOf(choice, window)

    fun choose(next: Float) {
        choice = next
        if (isWide(next)) wide = next
        keep(next)
    }

    internal fun follow(saved: Float) {
        choice = saved
        if (isWide(saved)) wide = saved
    }

    fun show() = choose(wide)

    fun collapse() = choose(DockSize.RAIL)

    fun grab() {
        dragged = shown()
        held = true
    }

    fun dragTo(next: Float) {
        dragged = next.coerceIn(0f, DockSize.most(window))
    }

    fun landing(): Float = DockSize.landing(dragged, window)

    suspend fun release() {
        width.snapTo(dragged)
        choose(landing())
        held = false
    }

    private fun isWide(choice: Float): Boolean = choice == DockSize.HALF || choice > DockSize.RAIL
}

@Composable
internal fun rememberSideDock(browser: Browser, allowed: Boolean): SideDock {
    val values by browser.store.settingValues.collectAsState()
    val saved = SidebarWidth.docked(values)
    val dock = remember(browser) { SideDock(saved) { browser.store.setNumber(SettingKey.SIDEBAR_DOCKED_WIDTH, it.toDouble()) } }
    val window = LocalWindowInfo.current.containerDpSize
    val live = allowed && DockSize.docks(window.width.value, window.height.value)
    val still = LocalReduceMotion.current
    LaunchedEffect(live, window) {
        dock.window = window.width.value
        dock.width.snapTo(dock.goal())
        dock.live = live
    }
    LaunchedEffect(saved) { if (!dock.held) dock.follow(saved) }
    LaunchedEffect(dock.choice, dock.held) {
        if (dock.held || !dock.live) return@LaunchedEffect
        if (still) dock.width.snapTo(dock.goal()) else dock.width.animateTo(dock.goal(), spring(Spring.DampingRatioNoBouncy, 520f))
    }
    return dock
}

object SidebarWidth {
    private const val SHARE = 52f
    const val LEAST_SHARE = 0.34f
    const val MOST_SHARE = 0.68f

    fun docked(values: Map<SettingKey, SettingValue>): Float = (values[SettingKey.SIDEBAR_DOCKED_WIDTH] as? SettingValue.Number)?.v1?.toFloat() ?: DockSize.REGULAR

    fun share(values: Map<SettingKey, SettingValue>): Float = ((values[SettingKey.SIDEBAR_SHARE] as? SettingValue.Number)?.v1?.toFloat() ?: SHARE) / 100f

    fun held(share: Float): Float = share.coerceIn(LEAST_SHARE, MOST_SHARE)

    fun saved(share: Float): Double = (held(share) * 100).roundToInt().toDouble()
}

internal fun Modifier.besideDock(dock: SideDock, onRight: Boolean, status: Float): Modifier = this
    .layout { measurable, constraints ->
        val taken = dock.shown()
        val gap = DockSize.gapBeside(taken).dp.roundToPx()
        val pane = taken.dp.roundToPx()
        val room = measurable.measure(Constraints.fixed((constraints.maxWidth - pane - gap).coerceAtLeast(1), (constraints.maxHeight - gap).coerceAtLeast(1)))
        layout(constraints.maxWidth, constraints.maxHeight) { room.place(if (onRight) gap else pane, 0) }
    }
    .graphicsLayer {
        val taken = dock.shown()
        if (taken <= 0f) return@graphicsLayer
        val share = DockSize.gapBeside(taken) / DockSize.GAP
        shape = CardShape(Rect(0f, status * share, size.width, size.height), SideDrawerSize.corner.toPx() * share)
        clip = true
    }

@Composable
internal fun DockPane(browser: Browser, state: GlassBarState, dock: SideDock, onRight: Boolean) {
    LaunchedEffect(dock.live) { if (dock.live && state.panel == GlassPanel.Tabs) state.close() }
    val shown by remember(dock) { derivedStateOf { dock.shown() > 0f } }
    val rail by remember(dock) { derivedStateOf { dock.shown() < DockSize.RAIL_UNDER } }
    if (!shown) return
    val dark = glassDark()
    Box(Modifier.fillMaxSize().drawBehind { drawRect(GlassInk.fill(state.toneNow(), dark, panel = true).copy(alpha = 1f)) }) {
        Box(
            Modifier
                .layout { measurable, constraints ->
                    val open = dock.shown()
                    val wide = (if (rail) DockSize.RAIL else maxOf(open, DockSize.LEAST)).dp.roundToPx()
                    val inner = (if (rail) minOf(open, DockSize.RAIL) else open).dp.roundToPx()
                    val pane = measurable.measure(Constraints.fixed(wide, constraints.maxHeight))
                    layout(constraints.maxWidth, constraints.maxHeight) { pane.place(if (onRight) constraints.maxWidth - inner else inner - wide, 0) }
                }
                .graphicsLayer { alpha = (dock.shown() / DockSize.RAIL).coerceIn(0f, 1f) }
                .semantics { paneTitle = "Sidebar" },
        ) {
            if (rail) {
                SideRail(browser, state, dark, onRight, dock::show)
            } else {
                TabsPanel(browser, state, dark, onRight) { DockHead(browser, state, dark, onRight, dock::collapse) }
            }
        }
    }
}

private class GripSpot {
    var coordinates: LayoutCoordinates? = null

    fun across(point: Offset): Float = (coordinates?.takeIf { it.isAttached }?.localToRoot(point) ?: point).x
}

private fun Modifier.edgeDrag(key: Any, onStart: () -> Unit, onEnd: () -> Unit, onMove: Density.(Float) -> Unit): Modifier = composed {
    val spot = remember { GripSpot() }
    val start by rememberUpdatedState(onStart)
    val end by rememberUpdatedState(onEnd)
    val move by rememberUpdatedState(onMove)
    onGloballyPositioned { spot.coordinates = it }.pointerInput(key) {
        var from = 0f
        detectHorizontalDragGestures(
            onDragStart = {
                from = spot.across(it)
                start()
            },
            onDragCancel = { end() },
            onDragEnd = { end() },
        ) { change, _ ->
            change.consume()
            move(spot.across(change.position) - from)
        }
    }
}

object GripWords {
    const val NAME = "Sidebar width"
    const val HALF = "Half the screen"
    const val REGULAR = "Regular"
    const val RAIL = "Icons only"
    const val HIDDEN = "Hidden"
    const val WIDER = "Wider"
    const val NARROWER = "Narrower"

    fun of(choice: Float): String = when (choice) {
        DockSize.HALF -> HALF
        DockSize.RAIL -> RAIL
        DockSize.HIDDEN -> HIDDEN
        DockSize.REGULAR -> REGULAR
        else -> "${choice.roundToInt()}"
    }
}

@Composable
private fun GripPill(held: Boolean, dark: Boolean, away: Color? = null, aside: Dp = 0.dp) {
    val ink = GlassInk.ink(dark)
    Box(
        Modifier
            .absoluteOffset(x = aside)
            .size(if (held) 8.dp else 6.dp, 72.dp)
            .background(away ?: ink.copy(alpha = if (held) 1f else 0.85f), Corners.pill)
            .then(if (away != null) Modifier.border(1.dp, ink.copy(alpha = 0.4f), Corners.pill) else Modifier),
    )
}

@Composable
internal fun DockGrip(state: GlassBarState, dock: SideDock, onRight: Boolean) {
    if (!dock.live) return
    val dark = glassDark()
    val haptics = LocalHapticFeedback.current
    val hidden by remember(dock) { derivedStateOf { !dock.held && dock.shown() <= 0f } }
    var began by remember { mutableFloatStateOf(0f) }
    var caught by remember { mutableStateOf<Float?>(null) }
    var letting by remember { mutableStateOf(0) }
    LaunchedEffect(letting) { if (dock.held) dock.release() }
    fun stop(landing: Float): Float? = landing.takeIf { it <= DockSize.RAIL }
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.CenterLeft) {
        Box(
            Modifier
                .layout { measurable, constraints ->
                    val grip = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
                    val pane = dock.shown().dp.roundToPx()
                    val edge = if (onRight) constraints.maxWidth - pane else pane
                    val x = (edge - grip.width / 2).coerceIn(0, constraints.maxWidth - grip.width)
                    layout(constraints.maxWidth, grip.height) { grip.place(x, 0) }
                }
                .width(DockSize.GRIP.dp)
                .then(if (hidden) Modifier.height(DockSize.HANDLE.dp).systemGestureExclusion() else Modifier.fillMaxHeight())
                .edgeDrag(
                    dock,
                    onStart = {
                        dock.grab()
                        began = dock.shown()
                        caught = stop(dock.landing())
                    },
                    onEnd = { letting += 1 },
                ) { moved ->
                    dock.dragTo(began + (if (onRight) -moved else moved) / density)
                    val now = stop(dock.landing())
                    if (now != caught && now != null) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                    caught = now
                }
                .semantics {
                    contentDescription = GripWords.NAME
                    stateDescription = GripWords.of(dock.choice)
                    customActions = listOf(DockSize.HALF, DockSize.REGULAR, DockSize.RAIL, DockSize.HIDDEN).map { size ->
                        CustomAccessibilityAction(GripWords.of(size)) { dock.choose(size); true }
                    }
                },
            contentAlignment = if (!hidden) Alignment.Center else if (onRight) AbsoluteAlignment.CenterRight else AbsoluteAlignment.CenterLeft,
        ) { GripPill(dock.held, dark, if (hidden) GlassInk.fill(state.toneNow(), dark, panel = true).copy(alpha = 1f) else null, if (hidden || dock.held) 0.dp else if (onRight) 4.dp else (-4).dp) }
    }
}

@Composable
internal fun DrawerGrip(browser: Browser, state: GlassBarState) {
    val stage = state.stage ?: return
    if (state.panel != GlassPanel.Tabs || !stage.resizes) return
    val dark = glassDark()
    val density = LocalDensity.current
    var began by remember { mutableFloatStateOf(0f) }
    var held by remember { mutableStateOf(false) }
    fun widen(by: Float) {
        val share = SidebarWidth.held(stage.pane / stage.screen + by)
        browser.store.setNumber(SettingKey.SIDEBAR_SHARE, SidebarWidth.saved(share))
    }
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        Box(
            Modifier
                .layout { measurable, constraints ->
                    val grip = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
                    val edge = with(density) { DockSize.GAP.dp.toPx() } / 2
                    val seam = if (stage.onRight) stage.card.right + edge else stage.card.left - edge
                    layout(constraints.maxWidth, constraints.maxHeight) { grip.place((seam - grip.width / 2f).roundToInt(), stage.card.top.roundToInt()) }
                }
                .width(DockSize.GRIP.dp)
                .height(with(density) { stage.card.height.toDp() })
                .graphicsLayer { alpha = ((state.sideShare() - 0.6f) / 0.4f).coerceIn(0f, 1f) }
                .edgeDrag(
                    state,
                    onStart = {
                        began = stage.pane / stage.screen
                        state.wideness = began
                        held = true
                    },
                    onEnd = {
                        held = false
                        state.wideness?.let { browser.store.setNumber(SettingKey.SIDEBAR_SHARE, SidebarWidth.saved(it)) }
                    },
                ) { moved -> state.wideness = SidebarWidth.held(began + (if (stage.onRight) -moved else moved) / stage.screen) }
                .semantics {
                    contentDescription = GripWords.NAME
                    stateDescription = "${(stage.pane / stage.screen * 100).roundToInt()} percent"
                    customActions = listOf(
                        CustomAccessibilityAction(GripWords.WIDER) { widen(0.1f); true },
                        CustomAccessibilityAction(GripWords.NARROWER) { widen(-0.1f); true },
                    )
                },
            contentAlignment = Alignment.Center,
        ) { GripPill(held, dark) }
    }
    SideEffect { if (!held && state.wideness?.let(SidebarWidth::saved) == SidebarWidth.saved(SidebarWidth.share(browser.store.settingValues.value))) state.wideness = null }
}
