package com.ardia.android.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalHapticFeedback
import kotlin.math.abs

enum class BarPull { Undecided, Pulled, NotOurs }

object BarFoldMath {
    const val PULL_DP = 12f
    const val LEAN = 0.7f

    fun pull(dx: Float, dy: Float, down: Boolean, slop: Float, density: Float): BarPull {
        val along = if (down) dy else -dy
        return when {
            maxOf(abs(dx), abs(dy)) > slop && along < abs(dx) * LEAN -> BarPull.NotOurs
            along >= maxOf(PULL_DP * density, slop) -> BarPull.Pulled
            else -> BarPull.Undecided
        }
    }

    fun held(dx: Float, dy: Float, heldMs: Long, slop: Float): Boolean = heldMs > GlassBarSize.HOLD_MS && maxOf(abs(dx), abs(dy)) <= slop
}

fun Modifier.barFoldGesture(down: Boolean, onPull: () -> Unit): Modifier = composed {
    val haptics = LocalHapticFeedback.current
    val pulled by rememberUpdatedState(onPull)
    pointerInput(down) {
        val slop = viewConfiguration.touchSlop
        awaitEachGesture {
            val first = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            var dx = 0f
            var dy = 0f
            var pull = BarPull.Undecided
            while (pull != BarPull.NotOurs) {
                val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == first.id } ?: break
                if (pull == BarPull.Undecided) {
                    if (BarFoldMath.held(dx, dy, change.uptimeMillis - first.uptimeMillis, slop)) break
                    val moved = change.positionChange()
                    dx += moved.x
                    dy += moved.y
                    pull = BarFoldMath.pull(dx, dy, down, slop, density)
                    if (pull == BarPull.Pulled) {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        pulled()
                    }
                }
                if (pull == BarPull.Pulled) change.consume()
                if (!change.pressed) break
            }
        }
    }
}
