package com.ardia.android.ui

import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import com.ardia.mobile.PinPlace
import com.ardia.mobile.Tab

enum class SideZone(val place: PinPlace?) {
    Open(null),
    Pinned(PinPlace.PINNED),
    Favorites(PinPlace.FAVORITES),
}

sealed interface SideLoad {
    val id: String
    val from: SideZone

    data class Open(val tab: Tab) : SideLoad {
        override val id get() = "tab:${tab.id}"
        override val from get() = SideZone.Open
    }

    data class Pin(val pin: SidePin, override val from: SideZone) : SideLoad {
        override val id get() = "pin:${pin.key}"
    }
}

data class SideEdges(val pinned: Float = -Float.MAX_VALUE, val open: Float = -Float.MAX_VALUE, val rising: Boolean = false, val favorites: Rect? = null) {
    fun zoneAt(point: Offset): SideZone = when {
        favorites == null -> zoneAt(point.y)
        favorites.contains(point) -> SideZone.Favorites
        else -> zoneAt(point.y).let { if (it == SideZone.Favorites) SideZone.Pinned else it }
    }

    fun landing(point: Offset, velocity: Offset, from: SideZone): SideZone {
        if (favorites == null) return landing(point.y, velocity.y, from)
        val now = zoneAt(point)
        if (now == SideZone.Favorites) return now
        val thrown = zoneAt(point + velocity * CARRY_SECONDS)
        return if (thrown == SideZone.Open && from != SideZone.Open) now else thrown
    }

    fun zoneAt(y: Float): SideZone = if (rising) risingAt(y) else when {
        y < pinned -> SideZone.Favorites
        y < open -> SideZone.Pinned
        else -> SideZone.Open
    }

    private fun risingAt(y: Float): SideZone = when {
        y < open -> SideZone.Open
        y < pinned -> SideZone.Pinned
        else -> SideZone.Favorites
    }

    fun landing(y: Float, velocityY: Float, from: SideZone): SideZone {
        val thrown = zoneAt(y + velocityY * CARRY_SECONDS)
        return if (thrown == SideZone.Open && from != SideZone.Open) zoneAt(y) else thrown
    }

    private companion object {
        const val CARRY_SECONDS = 0.18f
    }
}

class SideDrag {
    var load by mutableStateOf<SideLoad?>(null)
        private set
    var at by mutableStateOf(Offset.Zero)
        private set
    var moving by mutableStateOf(false)
        private set
    var edges by mutableStateOf(SideEdges())
    private var travelled = Offset.Zero

    val zone: SideZone? get() = if (moving) edges.zoneAt(at) else null

    fun holds(id: String): Boolean = moving && load?.id == id

    fun lift(load: SideLoad, at: Offset) {
        this.load = load
        this.at = at
        travelled = Offset.Zero
        moving = false
    }

    fun follow(at: Offset, amount: Offset, slop: Float) {
        this.at = at
        travelled += amount
        if (travelled.getDistance() > slop) moving = true
    }

    fun release(velocity: Offset): SideZone? {
        val from = load?.from
        val landed = if (moving && from != null) edges.landing(at, velocity, from) else null
        cancel()
        return landed
    }

    fun cancel() {
        load = null
        moving = false
    }
}

private class Placed {
    var coordinates: LayoutCoordinates? = null

    fun toRoot(point: Offset): Offset = coordinates?.takeIf { it.isAttached }?.localToRoot(point) ?: point
}

@Composable
fun Modifier.sideHold(drag: SideDrag, load: SideLoad, onMenu: () -> Unit, onLand: (SideLoad, SideZone) -> Unit): Modifier {
    val haptics = LocalHapticFeedback.current
    val held by rememberUpdatedState(load)
    val menu by rememberUpdatedState(onMenu)
    val land by rememberUpdatedState(onLand)
    val placed = remember { Placed() }
    return this
        .onGloballyPositioned { placed.coordinates = it }
        .semantics {
            onLongClick("More") {
                menu()
                true
            }
        }
        .pointerInput(drag, load.id) {
            val tracker = VelocityTracker()
            detectDragGesturesAfterLongPress(
                onDragStart = {
                    tracker.resetTracking()
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    drag.lift(held, placed.toRoot(it))
                },
                onDrag = { change, amount ->
                    change.consume()
                    val at = placed.toRoot(change.position)
                    tracker.addPosition(change.uptimeMillis, at)
                    val before = drag.zone
                    drag.follow(at, amount, viewConfiguration.touchSlop)
                    if (before != null && drag.zone != before) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                },
                onDragEnd = {
                    val load = held
                    val wasMoving = drag.moving
                    val zone = drag.release(tracker.calculateVelocity().let { Offset(it.x, it.y) })
                    if (!wasMoving) menu() else if (zone != null && zone != load.from) land(load, zone)
                },
                onDragCancel = drag::cancel,
            )
        }
}
