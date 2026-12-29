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
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull

@Stable
internal class DockedFold(folded: Boolean) {
    var ready by mutableStateOf(folded)
        private set

    fun hold() {
        ready = false
    }

    suspend fun settle(busy: () -> Boolean, calmMs: Long = CALM_MS) {
        while (!ready) {
            snapshotFlow(busy).first { !it }
            if (withTimeoutOrNull(calmMs) { snapshotFlow(busy).first { it } } == null) ready = true
        }
    }

    companion object {
        const val CALM_MS = 1_000L
    }
}

@Composable
internal fun rememberDockedFold(tabId: String, docked: Boolean, folded: Boolean, busy: () -> Boolean): DockedFold {
    val fold = remember(tabId) { DockedFold(folded) }
    val isBusy by rememberUpdatedState(busy)
    LaunchedEffect(fold, docked, fold.ready) {
        if (docked) fold.settle({ isBusy() }) else fold.hold()
    }
    return fold
}
