package com.ardia.android.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import com.ardia.android.browse.Surface
import com.ardia.mobile.PinPlace
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import com.ardia.mobile.SyncView
import com.ardia.mobile.TabSpaces
import com.ardia.mobile.ViewPinned
import com.ardia.mobile.ViewPinnedGroup
import com.ardia.mobile.ViewPinnedSection
import com.ardia.mobile.ViewPinnedTab
import com.ardia.mobile.ViewPinnedTile
import com.ardia.mobile.ViewProfile
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import com.ardia.android.spaces.PhonePins
import com.ardia.android.spaces.PhoneSpace
import com.ardia.android.spaces.SpaceBook
import com.ardia.android.spaces.SyncedSpace
import com.ardia.android.spaces.lineupOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GlassSidebarTest {
    private fun tab(key: String) = ViewPinnedTab(key = key, title = key, url = "https://$key.example/", icon = null)
    private fun group(key: String, vararg items: ViewPinnedSection) = ViewPinnedSection.Group(ViewPinnedGroup(key = key, name = key, icon = null, color = "blue", items = items.toList()))

    private fun profile(id: String, isDefault: Boolean, pinned: ViewPinned) = ViewProfile(
        syncId = id, name = id, color = null, icon = null, isDefault = isDefault, theme = null, sendTargets = emptyList(),
        deviceTabs = emptyList(), pinned = pinned, bookmarks = emptyList(), history = emptyList(), loginsOwner = "home", space = null, isFront = false, person = null,
    )

    private val view = SyncView(
        devices = emptyList(),
        profiles = listOf(
            profile("home", true, ViewPinned(tiles = listOf(ViewPinnedTile(tab("video"), null), ViewPinnedTile(tab("mail"), listOf(tab("inbox"), tab("sent")))), sections = emptyList())),
            profile("drone", false, ViewPinned(tiles = emptyList(), sections = listOf(ViewPinnedSection.Tab(tab("site")), group("docs", ViewPinnedSection.Tab(tab("rules")), group("old", ViewPinnedSection.Tab(tab("plan")))), group("empty")))),
        ),
        logins = emptyList(),
        loginsTruncated = false,
        search = null,
        look = null,
        spaceRules = null,
    )

    private fun spaces(current: String?) = TabSpaces(current = current, defaultId = "home", known = listOf("home", "drone"))

    @Test
    fun theSidebarHoldsThePinsOfTheShownSpaceOnly() {
        val home = SidePins.of(view, spaces("home"), incognito = false)
        assertEquals(listOf("video", "mail"), home.favorites.map { it.key })
        assertEquals(listOf("inbox", "sent"), home.favorites.last().folder.map { it.key })
        val drone = SidePins.of(view, spaces("drone"), incognito = false)
        assertTrue(drone.favorites.isEmpty())
        assertEquals(listOf("site", "docs"), drone.pinned.map { it.key })
        assertEquals(listOf("rules", "plan"), drone.pinned.last().folder.map { it.key })
    }

    @Test
    fun incognitoPhoneSpacesAndNoSyncShowNoPins() {
        assertEquals(SidePins.none, SidePins.of(view, spaces("home"), incognito = true))
        assertEquals(SidePins.none, SidePins.of(view, spaces("made-on-phone"), incognito = false))
        assertEquals(SidePins.none, SidePins.of(null, spaces("home"), incognito = false))
    }

    @Test
    fun aShortPullOrAFlickOpensAndAnotherPullDownCloses() {
        assertTrue(PanelPullMath.opens(up = 50f, velocityY = 0f, density = 1f))
        assertTrue(PanelPullMath.opens(up = 12f, velocityY = -900f, density = 1f))
        assertFalse(PanelPullMath.opens(up = 30f, velocityY = 0f, density = 1f))
        assertFalse(PanelPullMath.opens(up = 200f, velocityY = 900f, density = 1f))
        assertTrue(PanelPullMath.closes(down = 50f, velocityY = 0f, density = 1f))
        assertFalse(PanelPullMath.closes(down = 30f, velocityY = 0f, density = 1f))
    }

    @Test
    fun theSidebarWalksEverySpaceInTheOrderOfTheComputer() {
        val book = SpaceBook(
            synced = listOf(
                SyncedSpace("main", "main", "MAIN", null, null, true),
                SyncedSpace("work", "work", "AFM", null, null, false),
                SyncedSpace("main-second", "second", "MAIN", null, null, false, place = "main"),
                SyncedSpace("drone", "main", "Drone", null, null, false),
            ),
            spaces = listOf(PhoneSpace("pocket", "main", "AFM", "plum", "star.fill")),
        )
        val lineup = lineupOf(book)
        assertEquals(listOf("main", "work", "drone", "pocket"), lineup.line.map { it.id })
        assertEquals(listOf("main-second", "work", "drone", "pocket"), lineup.lineShowing(lineup.holding("main-second")).map { it.id })
        assertEquals(null, lineup.memberFor("drone", "second"))
    }

    @Test
    fun aShortSwipeOnTheIconsTurnsOneSpaceItsOwnWay() {
        assertEquals(2, StripTurn.landing(moved = 0.3f, velocityDp = 0f, began = 1, count = 4))
        assertEquals(0, StripTurn.landing(moved = -0.3f, velocityDp = 0f, began = 1, count = 4))
        assertEquals(1, StripTurn.landing(moved = 0.05f, velocityDp = 0f, began = 1, count = 4))
        assertEquals(2, StripTurn.landing(moved = 0.05f, velocityDp = 600f, began = 1, count = 4))
        assertEquals(1, StripTurn.landing(moved = 0.3f, velocityDp = -600f, began = 1, count = 4))
        assertEquals(3, StripTurn.landing(moved = 0.3f, velocityDp = 600f, began = 3, count = 4))
    }

    @Test
    fun theDrawerFollowsThePullAndNeverPassesItsEdge() {
        val state = GlassBarState(CoroutineScope(Job()))
        assertEquals(0f, state.sideShare())
        state.open(GlassPanel.Tabs)
        state.grab(0f)
        state.pullTo(0.4f)
        assertEquals(0.4f, state.sideShare())
        state.pullTo(1.05f)
        assertEquals(1f, state.sideShare())
    }

    @Test
    fun thePageGrowsFromTheCardToTheWholeScreen() {
        val screen = Size(1080f, 2400f)
        val stage = SideStage.of(screen, top = 130f, bottom = 60f, far = 0f, density = 2.625f)
        assertTrue(stage.card.bottom < stage.tiles.top)
        assertTrue(stage.tiles.bottom < screen.height - 60f)
        assertTrue(stage.card.width > screen.width * 0.42f)
        assertEquals(SidePose(1f, Rect(0f, 0f, 1080f, 2400f), 0f), stage.poseAt(0f, screen))
        val open = stage.poseAt(1f, screen)
        assertEquals(stage.card, open.frame)
        assertTrue(open.window.right <= screen.width && open.window.bottom <= screen.height + 1f)
        val wide = SideStage.of(Size(2400f, 1080f), top = 60f, bottom = 60f, far = 0f, density = 2.625f)
        assertTrue(wide.card.height > 0f)
        assertTrue(wide.poseAt(1f, Size(2400f, 1080f)).window.right <= 2401f)
    }

    @Test
    fun theSidebarOnTheRightIsTheMirrorOfTheLeftOne() {
        val screen = Size(1080f, 2400f)
        val left = SideStage.of(screen, top = 130f, bottom = 60f, far = 0f, density = 2.625f)
        val right = SideStage.of(screen, top = 130f, bottom = 60f, far = 0f, density = 2.625f, onRight = true)
        assertEquals(left.pane, right.pane)
        assertEquals(screen.width - left.card.right, right.card.left, 0.01f)
        assertEquals(screen.width - left.card.left, right.card.right, 0.01f)
        assertEquals(screen.width - left.tiles.left, right.tiles.right, 0.01f)
        assertEquals(-left.outward, right.outward)
        assertEquals(right.card, right.poseAt(1f, screen).frame)
        assertEquals(SidebarSide.Left, SidebarSide.of(emptyMap()))
        assertEquals(SidebarSide.Right, SidebarSide.of(mapOf(SettingKey.SIDEBAR_ON_RIGHT to SettingValue.Bool(true))))
    }

    @Test
    fun pinsMadeOnThePhoneNeedNoComputerAndSurviveARestart() {
        var saved: String? = null
        val pins = PhonePins(null) { saved = it }
        val key = pins.pin("home", PinPlace.PINNED, "Site", "https://site.example/", null)
        assertTrue(PhonePins.isPhonePin(key))
        assertEquals(key, pins.pin("home", PinPlace.FAVORITES, "Site", "https://site.example/", null))
        val again = PhonePins(saved) { saved = it }
        assertEquals(listOf(key), SidePins.none.plus(again.all.value).favorites.map { it.key })
        assertTrue(SidePins.none.plus(again.all.value).pinned.isEmpty())
        again.unpin(key)
        assertTrue(PhonePins(saved) {}.all.value.isEmpty())
    }

    @Test
    fun fourButtonsAreAlwaysUnderThePage() {
        assertEquals(SideTile.COUNT, SideTile.shown(separatesPrivatePages = true).size)
        assertEquals(SideTile.COUNT, SideTile.shown(separatesPrivatePages = false).size)
        assertFalse(SideTile.Incognito in SideTile.shown(separatesPrivatePages = false))
    }

    @Test
    fun theShelfGrowsWithItsFavoritesAndKeepsItsButtonsWide() {
        assertEquals(3, ShelfSize.columns(213f))
        assertEquals(2, ShelfSize.columns(124f))
        assertEquals(1, ShelfSize.lines(0, 213f, 900f))
        assertEquals(1, ShelfSize.lines(3, 213f, 900f))
        assertEquals(2, ShelfSize.lines(4, 213f, 900f))
        assertEquals(2, ShelfSize.lines(20, 213f, 900f))
        assertEquals(1, ShelfSize.lines(20, 213f, 400f))
        assertEquals(1, ShelfSize.actionLines(192f))
        assertEquals(2, ShelfSize.actionLines(124f))
        assertTrue(ShelfSize.height(4, 213f, 900f) > ShelfSize.height(3, 213f, 900f))
        assertEquals(ShelfSize.actions(213f), ShelfSize.height(null, 213f, 900f))
        assertEquals(ShelfSize.height(1, 213f, 900f), ShelfSize.ROW + ShelfSize.EDGE + ShelfSize.actions(213f), 0.01f)
    }

    @Test
    fun aRowActsOnlyPastItsHalfAndOnlyWhereItHasAnAction() {
        assertTrue(SwipeMath.commits(-60f, 100f, toLeft = true, toRight = false))
        assertFalse(SwipeMath.commits(-40f, 100f, toLeft = true, toRight = false))
        assertFalse(SwipeMath.commits(60f, 100f, toLeft = true, toRight = false))
        assertEquals(-60f, SwipeMath.pulled(-60f, toLeft = true, toRight = false))
        assertTrue(SwipeMath.pulled(60f, toLeft = true, toRight = false) < 20f)
    }

    @Test
    fun aTabIsDroppedOnTheShelfUnderThePage() {
        val beside = SideEdges(pinned = 800f, open = 600f, rising = true, favorites = Rect(0f, 700f, 200f, 850f))
        assertEquals(SideZone.Favorites, beside.zoneAt(Offset(100f, 750f)))
        assertEquals(SideZone.Pinned, beside.zoneAt(Offset(300f, 750f)))
        assertEquals(SideZone.Pinned, beside.zoneAt(Offset(300f, 900f)))
        assertEquals(SideZone.Open, beside.landing(Offset(300f, 300f), Offset.Zero, SideZone.Pinned))
        assertEquals(SideZone.Favorites, beside.landing(Offset(100f, 750f), Offset(0f, -9000f), SideZone.Open))
        assertEquals(SideZone.Pinned, beside.landing(Offset(300f, 700f), Offset(0f, -9000f), SideZone.Pinned))
        assertEquals("4 tabs, 2 pinned", SpaceCardWords.holds(4, 2))
        assertEquals("1 tab", SpaceCardWords.holds(1, 0))
    }

    private val edges = SideEdges(pinned = 300f, open = 500f)

    @Test
    fun aHeldTabLandsWhereItIsLetGoOrThrown() {
        assertEquals(SideZone.Open, edges.landing(700f, 0f, SideZone.Open))
        assertEquals(SideZone.Pinned, edges.landing(440f, 0f, SideZone.Open))
        assertEquals(SideZone.Favorites, edges.landing(240f, 0f, SideZone.Open))
        assertEquals(SideZone.Pinned, edges.landing(700f, -1500f, SideZone.Open))
        assertEquals(SideZone.Favorites, edges.landing(700f, -4000f, SideZone.Open))
        assertEquals(SideZone.Open, edges.landing(440f, 2000f, SideZone.Open))
        assertEquals(SideZone.Open, SideEdges().landing(10f, 0f, SideZone.Open))
    }

    @Test
    fun aPinIsOnlyUnpinnedWhereItIsPutDownNeverByAThrow() {
        assertEquals(SideZone.Favorites, edges.landing(240f, 9000f, SideZone.Favorites))
        assertEquals(SideZone.Pinned, edges.landing(240f, 900f, SideZone.Favorites))
        assertEquals(SideZone.Open, edges.landing(700f, 0f, SideZone.Pinned))
    }

    @Test
    fun theThumbLayoutRunsFromOpenTabsDownToFavorites() {
        val rising = SideEdges(pinned = 800f, open = 600f, rising = true)
        assertEquals(SideZone.Open, rising.landing(500f, 0f, SideZone.Open))
        assertEquals(SideZone.Pinned, rising.landing(700f, 0f, SideZone.Open))
        assertEquals(SideZone.Favorites, rising.landing(900f, 0f, SideZone.Open))
        assertEquals(SideZone.Favorites, rising.landing(500f, 4000f, SideZone.Open))
        assertEquals(SideZone.Pinned, rising.landing(700f, -9000f, SideZone.Pinned))
        assertEquals(SidebarLayout.Bottom, SidebarLayout.of(emptyMap()))
        assertEquals(SidebarLayout.Top, SidebarLayout.of(mapOf(SettingKey.SIDEBAR_AT_BOTTOM to SettingValue.Bool(false))))
        assertEquals(19, SideList.firstShown(selected = 17, count = 20, rising = true))
        assertEquals(1, SideList.firstShown(selected = 2, count = 20, rising = true))
        assertEquals(16, SideList.firstShown(selected = 17, count = 20, rising = false))
    }

    @Test
    fun theDrawerKeepsTheWidthYouChose() {
        val cover = Size(904f, 2316f)
        fun stage(share: Float, onRight: Boolean = false) = SideStage.of(cover, top = 130f, bottom = 60f, far = 0f, density = 2.625f, onRight = onRight, share = share)
        assertEquals(904f * 0.38f, stage(0.38f).pane, 0.01f)
        assertEquals(904f * 0.6f, cover.width - stage(0.6f, onRight = true).card.right, 0.01f)
        assertTrue(stage(0.5f).resizes)
        assertFalse(SideStage.of(Size(2400f, 1080f), top = 60f, bottom = 60f, far = 0f, density = 2.625f).resizes)
        assertEquals(0.52f, SidebarWidth.share(emptyMap()))
        assertEquals(0.6f, SidebarWidth.share(mapOf(SettingKey.SIDEBAR_SHARE to SettingValue.Number(60.0))))
        assertEquals(34.0, SidebarWidth.saved(0.1f), 0.0)
        assertEquals(68.0, SidebarWidth.saved(0.9f), 0.0)
    }

    @Test
    fun onlyAnUnfoldedScreenKeepsTheSidebarInView() {
        assertTrue(DockSize.docks(932f, 704f))
        assertTrue(DockSize.docks(690f, 829f))
        assertFalse(DockSize.docks(475f, 751f))
        assertFalse(DockSize.docks(915f, 412f))
    }

    @Test
    fun aDraggedSidebarLandsOnTheHingeTheRailOrAway() {
        val window = 932f
        assertEquals(DockSize.HIDDEN, DockSize.landing(20f, window))
        assertEquals(DockSize.RAIL, DockSize.landing(90f, window))
        assertEquals(DockSize.LEAST, DockSize.landing(180f, window))
        assertEquals(340f, DockSize.landing(340f, window))
        assertEquals(DockSize.HALF, DockSize.landing(450f, window))
        assertEquals(window / 2, DockSize.widthOf(DockSize.HALF, window))
        assertEquals(DockSize.most(window), DockSize.widthOf(2000f, window))
        assertEquals(0f, DockSize.gapBeside(0f))
        assertEquals(DockSize.GAP, DockSize.gapBeside(DockSize.RAIL))
    }

    @Test
    fun theDockComesBackAtTheWidthItHad() {
        val kept = mutableListOf<Float>()
        val dock = SideDock(DockSize.HALF) { kept += it }
        assertTrue(dock.full)
        dock.collapse()
        assertFalse(dock.full)
        dock.show()
        assertEquals(listOf(DockSize.RAIL, DockSize.HALF), kept)
        assertEquals(0f, dock.shown())
        assertEquals(DockSize.REGULAR, SidebarWidth.docked(emptyMap()))
        val hidden = SideDock(DockSize.HIDDEN) {}
        hidden.show()
        assertEquals(DockSize.REGULAR, hidden.choice)
    }

    @Test
    fun aHoldWithoutMovingLandsNowhere() {
        val drag = SideDrag()
        drag.edges = edges
        val pin = SideLoad.Pin(SidePin("site", "Site", null, null, SideLink("site", "Site", "https://site.example/", null), emptyList()), SideZone.Pinned)
        drag.lift(pin, Offset(10f, 440f))
        drag.follow(Offset(10f, 437f), Offset(0f, -3f), slop = 8f)
        assertFalse(drag.moving)
        assertEquals(null, drag.release(Offset(0f, -5000f)))
        drag.lift(pin, Offset(10f, 440f))
        drag.follow(Offset(10f, 240f), Offset(0f, -200f), slop = 8f)
        assertTrue(drag.holds("pin:site"))
        assertEquals(SideZone.Favorites, drag.zone)
        assertEquals(SideZone.Favorites, drag.release(Offset(0f, 0f)))
        assertEquals(null, drag.load)
    }

    @Test
    fun theTabsPanelStaysWhileSpacesChangeAndLeavesForTheDeck() {
        val state = GlassBarState(CoroutineScope(Job()))
        assertFalse(state.staysOver(Surface.Start, covered = false))
        state.open(GlassPanel.Tabs)
        assertTrue(state.staysOver(Surface.Start, covered = false))
        assertTrue(state.staysOver(Surface.Browsing, covered = false))
        assertFalse(state.staysOver(Surface.Browsing, covered = true))
        assertFalse(state.staysOver(Surface.Deck, covered = false))
    }
}
