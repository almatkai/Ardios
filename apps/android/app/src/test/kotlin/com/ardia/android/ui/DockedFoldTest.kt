package com.ardia.android.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DockedFoldTest {
    @Test
    fun barStaysOpenForASecondBeforeItFolds() = runBlocking {
        assertEquals(1_000L, DockedFold.CALM_MS)
        val fold = DockedFold(folded = false)
        val settling = launch(start = CoroutineStart.UNDISPATCHED) { fold.settle({ false }, calmMs = 40L) }
        assertFalse(fold.ready)
        settling.join()
        assertTrue(fold.ready)
    }

    @Test
    fun barThatIsAlreadyAPillStaysOne() {
        assertTrue(DockedFold(folded = true).ready)
    }

    @Test
    fun barNeverFoldsUnderAFingerOrAMovingCard() = runBlocking {
        var busy by mutableStateOf(true)
        val fold = DockedFold(folded = false)
        val settling = launch(start = CoroutineStart.UNDISPATCHED) { fold.settle({ busy }, calmMs = 0L) }
        repeat(20) { yield() }
        assertFalse(fold.ready)
        busy = false
        Snapshot.sendApplyNotifications()
        settling.join()
        assertTrue(fold.ready)
    }

    @Test
    fun trayCoversOnlyWhatThePageHasNotDrawnYet() {
        val lag = PageLag()
        assertEquals(0, lag.behind(2000, 48))
        lag.drawn = 1980
        assertEquals(20, lag.behind(2000, 48))
        assertEquals(48, lag.behind(2100, 48))
        assertEquals(0, lag.behind(1900, 48))
        lag.drawn = 2000
        assertEquals(0, lag.behind(2000, 48))
    }
}
