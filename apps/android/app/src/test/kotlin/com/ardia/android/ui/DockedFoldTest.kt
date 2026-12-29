package com.ardia.android.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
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

    @Test
    fun waitComesFromTheSettingAndStartsAtOneSecond() {
        fun saved(seconds: Double) = mapOf<SettingKey, SettingValue>(SettingKey.COLLAPSE_DELAY to SettingValue.Number(seconds))
        assertEquals(1_000L, DockedFold.calmMs(emptyMap()))
        assertEquals(2_500L, DockedFold.calmMs(saved(2.5)))
        assertEquals(0L, DockedFold.calmMs(saved(0.0)))
        assertEquals(5_000L, DockedFold.calmMs(saved(60.0)))
    }

    @Test
    fun sliderStopsOnHalfSecondsAndNamesThem() {
        assertEquals(listOf(0f, 1f, 1.5f, 5f), listOf(0.1f, 1.2f, 1.3f, 9f).map(DockedFold::snapped))
        assertEquals(listOf("Right Away", "0.5 s", "1 s", "5 s"), listOf(0f, 0.5f, 1f, 5f).map(DockedFold::label))
    }
}
