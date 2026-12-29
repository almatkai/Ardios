package com.ardia.android.ui

import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback

object PanelPullMath {
    const val LANDS_DP = 44f
    const val FLICK_DP = 260f

    fun opens(up: Float, velocityY: Float, density: Float): Boolean {
        if (velocityY < -FLICK_DP * density) return true
        return up > LANDS_DP * density && velocityY < FLICK_DP * density
    }

    fun closes(down: Float, velocityY: Float, density: Float): Boolean = opens(down, -velocityY, density)
}

fun Modifier.deckPullGesture(onDeck: () -> Unit): Modifier = composed {
    val density = LocalDensity.current.density
    val haptics = LocalHapticFeedback.current
    val open by rememberUpdatedState(onDeck)
    pointerInput(density) {
        val tracker = VelocityTracker()
        var up = 0f
        detectVerticalDragGestures(
            onDragStart = {
                tracker.resetTracking()
                up = 0f
            },
            onDragEnd = {
                if (PanelPullMath.opens(up, tracker.calculateVelocity().y, density)) {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    open()
                }
            },
        ) { change, dy ->
            change.consume()
            tracker.addPosition(change.uptimeMillis, change.position)
            up -= dy
        }
    }
}
