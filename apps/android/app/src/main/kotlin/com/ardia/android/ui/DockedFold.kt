package com.ardia.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull

@Stable
internal class DockedFold(folded: Boolean) {
    var ready by mutableStateOf(folded)
        private set

    fun hold() {
        ready = false
    }

    suspend fun settle(busy: () -> Boolean, calmMs: Long) {
        while (!ready) {
            snapshotFlow(busy).first { !it }
            if (withTimeoutOrNull(calmMs) { snapshotFlow(busy).first { it } } == null) ready = true
        }
    }

    companion object {
        const val SECONDS = 1f
        const val MOST_SECONDS = 5f
        const val STEP = 0.5f
        const val STOPS = 9

        fun seconds(values: Map<SettingKey, SettingValue>): Float =
            (values[SettingKey.COLLAPSE_DELAY] as? SettingValue.Number)?.v1?.toFloat()?.coerceIn(0f, MOST_SECONDS) ?: SECONDS

        fun calmMs(values: Map<SettingKey, SettingValue>): Long = (seconds(values) * 1_000f).toLong()

        fun snapped(seconds: Float): Float = ((seconds / STEP).roundToInt() * STEP).coerceIn(0f, MOST_SECONDS)

        fun label(seconds: Float): String = when (val shown = snapped(seconds)) {
            0f -> "Right Away"
            shown.toInt().toFloat() -> "${shown.toInt()} s"
            else -> "$shown s"
        }
    }
}

@Composable
internal fun rememberDockedFold(tabId: String, docked: Boolean, folded: Boolean, calmMs: Long, busy: () -> Boolean): DockedFold {
    val fold = remember(tabId) { DockedFold(folded) }
    val isBusy by rememberUpdatedState(busy)
    LaunchedEffect(fold, docked, fold.ready, calmMs) {
        if (docked) fold.settle({ isBusy() }, calmMs) else fold.hold()
    }
    return fold
}
