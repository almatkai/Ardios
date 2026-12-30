package com.ardia.android.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DockSizeTest {
    private val choices = listOf(DockSize.HIDDEN, DockSize.RAIL, DockSize.HALF, DockSize.LEAST, DockSize.REGULAR, 900f)

    @Test
    fun pictureInPictureWindowNeverThrows() {
        assertEquals(160f, DockSize.widthOf(DockSize.REGULAR, 235.33f), 0.1f)
        assertEquals(160f, DockSize.landing(DockSize.REGULAR, 235.33f), 0.6f)
    }

    @Test
    fun everyWindowWidthGivesADockThatFits() {
        for (window in 0..2400) {
            val most = DockSize.most(window.toFloat())
            for (choice in choices) {
                val width = DockSize.widthOf(choice, window.toFloat())
                assertTrue("choice $choice in $window", width <= maxOf(most, window / 2f, DockSize.RAIL))
            }
            for (dragged in 0..window step 7) {
                val landing = DockSize.landing(dragged.toFloat(), window.toFloat())
                assertTrue("dragged $dragged in $window", landing == DockSize.HALF || landing <= maxOf(most + 0.5f, DockSize.RAIL))
            }
        }
    }

    @Test
    fun wideWindowsKeepTheLeastWidth() {
        assertEquals(DockSize.LEAST, DockSize.widthOf(DockSize.RAIL + 1f, 1000f), 0f)
        assertEquals(DockSize.REGULAR, DockSize.widthOf(DockSize.REGULAR, 1000f), 0f)
    }
}
