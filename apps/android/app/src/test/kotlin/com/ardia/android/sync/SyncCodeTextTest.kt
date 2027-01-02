package com.ardia.android.sync

import org.junit.Assert.assertEquals
import org.junit.Test

class SyncCodeTextTest {
    @Test
    fun aCodeBrokenAcrossLinesIsJoinedAgain() {
        assertEquals("ardios-link:1:abcdef", SyncCodeText.clean(" ardios-link:1:abc\n def\u00a0\r\n"))
    }
}
