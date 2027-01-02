package com.ardia.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import kotlin.math.abs
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

internal class SwipeAct(val label: String, val icon: ImageVector, val danger: Boolean = false, val run: () -> Unit)

object SwipeMath {
    const val COMMITS = 0.5f
    private const val STIFF = 0.18f

    fun pulled(raw: Float, toLeft: Boolean, toRight: Boolean): Float = if (raw < 0f && toLeft || raw > 0f && toRight) raw else raw * STIFF

    fun commits(raw: Float, width: Float, toLeft: Boolean, toRight: Boolean): Boolean =
        width > 0f && (raw < 0f && toLeft || raw > 0f && toRight) && abs(raw) > width * COMMITS
}

@Composable
internal fun SideSwipe(left: SwipeAct?, right: SwipeAct?, dark: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    if (left == null && right == null) return Box(modifier) { content() }
    val offset = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val still = LocalReduceMotion.current
    val toLeft by rememberUpdatedState(left)
    val toRight by rememberUpdatedState(right)
    val side by remember { derivedStateOf { if (offset.value < 0f) -1 else if (offset.value > 0f) 1 else 0 } }
    val shown = when (side) {
        -1 -> left
        1 -> right
        else -> null
    }
    Box(
        modifier
            .clip(Corners.of(SideSize.corner))
            .semantics {
                customActions = listOfNotNull(left, right).map { act ->
                    CustomAccessibilityAction(act.label) {
                        act.run()
                        true
                    }
                }
            }
            .pointerInput(Unit) {
                var raw = 0f
                var armed = false
                fun settle(commit: Boolean) {
                    val act = if (raw < 0f) toLeft else toRight
                    scope.launch {
                        if (!commit || act == null) {
                            if (still) offset.snapTo(0f) else offset.animateTo(0f, spring(Spring.DampingRatioNoBouncy, Spring.StiffnessMedium))
                            return@launch
                        }
                        val away = if (raw < 0f) -size.width.toFloat() else size.width.toFloat()
                        if (still) offset.snapTo(away) else offset.animateTo(away, tween(140))
                        act.run()
                        delay(LINGERS_MS)
                        offset.snapTo(0f)
                    }
                }
                detectHorizontalDragGestures(
                    onDragStart = {
                        raw = 0f
                        armed = false
                    },
                    onDragCancel = { settle(false) },
                    onDragEnd = { settle(armed) },
                ) { change, dx ->
                    change.consume()
                    raw += dx
                    val now = SwipeMath.commits(raw, size.width.toFloat(), toLeft != null, toRight != null)
                    if (now != armed) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                    armed = now
                    val at = SwipeMath.pulled(raw, toLeft != null, toRight != null)
                    scope.launch { offset.snapTo(at) }
                }
            },
    ) {
        if (shown != null) {
            val ground = if (shown.danger) GlassInk.danger(dark) else MaterialTheme.colorScheme.primary
            val ink = if (shown.danger) (if (dark) GlassInk.deep else GlassInk.onBadge) else MaterialTheme.colorScheme.onPrimary
            Row(
                Modifier
                    .matchParentSize()
                    .drawBehind {
                        val wide = (abs(offset.value) - 4.dp.toPx()).coerceAtLeast(0f)
                        val x = if (offset.value < 0f) size.width - wide else 0f
                        drawRoundRect(ground, Offset(x, 0f), Size(wide, size.height), CornerRadius(SideSize.corner.toPx()))
                    }
                    .graphicsLayer { alpha = (abs(offset.value) / LABEL_ROOM.dp.toPx()).coerceIn(0f, 1f).let { it * it } }
                    .padding(horizontal = 12.dp)
                    .clearAndSetSemantics {},
                horizontalArrangement = Arrangement.spacedBy(6.dp, if (side < 0) AbsoluteAlignment.Right else AbsoluteAlignment.Left),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Symbol(shown.icon, size = 16.dp, tint = ink)
                Text(shown.label, style = MaterialType.labelLarge, color = ink, maxLines = 1, softWrap = false)
            }
        }
        Box(Modifier.graphicsLayer { translationX = offset.value }) { content() }
    }
}

private const val LINGERS_MS = 400L
private const val LABEL_ROOM = 72
