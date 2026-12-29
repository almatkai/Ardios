package com.ardia.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

@Stable
internal class PageLag {
    var laidOut by mutableIntStateOf(UNKNOWN)
    var drawn by mutableIntStateOf(UNKNOWN)

    fun behind(height: Int, most: Int): Int = if (drawn == UNKNOWN) 0 else (height - drawn).coerceIn(0, most)

    companion object {
        private const val UNKNOWN = -1
        const val FRAMES = 2
        val most = 16.dp
    }
}

@Composable
internal fun rememberPageLag(): PageLag {
    val lag = remember { PageLag() }
    LaunchedEffect(lag) {
        snapshotFlow { lag.laidOut }.collect { height ->
            launch {
                repeat(PageLag.FRAMES) { withFrameNanos {} }
                lag.drawn = height
            }
        }
    }
    return lag
}
