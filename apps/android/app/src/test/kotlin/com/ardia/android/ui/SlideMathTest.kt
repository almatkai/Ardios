package com.ardia.android.ui

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test

class SlideMathTest {
    @Test
    fun theFurtherTheFingerWentTheShorterTheEntry() {
        assertEquals(1f, SlideMath.entry(0f), 0f)
        assertEquals(0.4f, SlideMath.entry(0.6f), 0.001f)
        assertEquals(0.35f, SlideMath.entry(1f), 0.001f)
    }

    @Test
    fun thePageLeansOnlyWhileTheReelIsHeld() = runBlocking {
        val reel = ReelState(1)
        reel.position.snapTo(1.5f)
        assertEquals(0f, reel.lean(), 0f)
        reel.dragging = true
        assertEquals(0.5f, reel.lean(), 0.001f)
        reel.position.snapTo(3f)
        assertEquals(1f, reel.lean(), 0f)
        reel.position.snapTo(0.25f)
        assertEquals(-0.75f, reel.lean(), 0.001f)
        reel.dragging = false
        assertEquals(0f, reel.lean(), 0f)
    }
}
