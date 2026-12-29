package com.ardia.android.ui

import androidx.compose.ui.geometry.Size
import com.ardia.mobile.Tab
import com.ardia.mobile.TabOrigin
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Test

class MenuGlideTest {
    private val picture = Size(540f, 1000f)
    private val box = Size(1080f, 2150f)

    @Test
    fun menuIsCutAtItsOwnTopAndLandsWhereTheTallerPageHasIt() {
        val landed = MenuGlide.landedHeight(window = 2400f, status = 100f, navigation = 60f, barRoom = 160f)
        assertEquals(2080f, landed, 0.01f)
        assertEquals(1784f, MenuGlide.cut(picture, box, 0.2f), 0.01f)
        assertEquals(80f, MenuGlide.drop(picture, box, landed, 120f), 0.01f)
    }

    @Test
    fun pictureThatAlreadyFitsDoesNotMove() {
        assertEquals(0f, MenuGlide.drop(picture, box, 2000f, 120f), 0f)
        assertEquals(-100f, MenuGlide.drop(picture, box, 1900f, 120f), 0f)
        assertEquals(-120f, MenuGlide.drop(picture, box, 1800f, 120f), 0f)
        assertEquals(120f, MenuGlide.drop(picture, box, 2500f, 120f), 0f)
    }

    @Test
    fun pageWithoutAMeasuredMenuStaysWhole() {
        assertEquals(0f, MenuGlide.cut(picture, box, 0f), 0f)
        assertEquals(0f, MenuGlide.cut(Size(540f, 300f), box, 0.2f), 0f)
    }

    @Test
    fun barFoldsWithTheCardInsteadOfAfterIt() = runBlocking {
        val controller = DeckTransitionController()
        val page = DeckRect(0f, 0f, 1080f, 2400f)
        val card = DeckRect(162f, 360f, 751f, 1669f)
        controller.startOpenTab(tab(), page, card, 24f, 10f)
        controller.syncTo(requireNotNull(controller.active))
        assertEquals(0f, controller.folded(1f), 0f)
        assertEquals(0f, controller.landing(), 0f)
        controller.progress.snapTo(0.4f)
        assertEquals(0.6f, controller.folded(1f), 0.001f)
        assertEquals(0.6f, controller.landing(), 0.001f)
        assertEquals(0f, controller.folded(0f), 0f)
        controller.progress.snapTo(0f)
        assertEquals(1f, controller.folded(1f), 0f)
        controller.markExpanded(requireNotNull(controller.active).serial)
        assertEquals(1f, controller.landing(), 0f)
    }

    private fun tab() = Tab(
        id = "a", url = "https://example.com", title = "A", faviconUrl = null, themeColor = null, snapshotFile = null,
        isPrivate = false, pinnedKey = null, position = 0.0, createdMs = 0L, lastActiveMs = 0L, origin = TabOrigin.TYPED,
        archivedAtMs = null, spaceId = null, receivedKey = null, receivedFromDevice = null,
    )
}
