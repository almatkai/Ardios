package com.ardia.android.spaces

import com.ardia.mobile.PinPlace
import com.ardia.mobile.ViewPinned
import com.ardia.mobile.ViewPinnedGroup
import com.ardia.mobile.ViewPinnedSection
import com.ardia.mobile.ViewPinnedTab
import com.ardia.mobile.ViewPinnedTile
import com.ardia.mobile.ViewProfile
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PinSharingTest {
    private fun tab(key: String) = ViewPinnedTab(key = key, title = key, url = "https://$key.example/", icon = null)

    private fun profile(id: String, owner: String, pinned: ViewPinned = ViewPinned(emptyList(), emptyList())) = ViewProfile(
        syncId = id, name = id, color = null, icon = null, isDefault = id == "home", theme = null, sendTargets = emptyList(), deviceTabs = emptyList(),
        pinned = pinned, bookmarks = emptyList(), history = emptyList(), loginsOwner = owner, space = null, isFront = false, person = null,
    )

    private fun pin(space: String, place: PinPlace, page: String = "news") = PhonePin("phone-$page", space, place, page, "https://$page.example/", null)

    private val synced = listOf(profile("home", "home"), profile("read", "home"), profile("work", ""))
    private val lineup = lineupOf(
        SpaceBook(
            profiles = SpaceBook().profiles + PhoneProfile("school", "School", "yellow"),
            spaces = SpaceBook().spaces + PhoneSpace("notes", "work", "Notes", "yellow", "star.fill") + PhoneSpace("class", "school", "Class", "yellow", "star.fill"),
            synced = synced.map(SyncedSpace::of),
        ),
    )

    @Test
    fun `a pin in a shared space goes to that space`() {
        assertEquals("read", syncedHome(pin("read", PinPlace.PINNED), synced, lineup))
        assertEquals("read", syncedHome(pin("read", PinPlace.FAVORITES), synced, lineup))
    }

    @Test
    fun `a phone space keeps its pins and shares its Favorites with the Mac profile it is in`() {
        assertNull(syncedHome(pin("notes", PinPlace.PINNED), synced, lineup))
        assertEquals("work", syncedHome(pin("notes", PinPlace.FAVORITES), synced, lineup))
        assertNull(syncedHome(pin("class", PinPlace.FAVORITES), synced, lineup))
        assertNull(syncedHome(pin("read", PinPlace.PINNED), emptyList(), lineup))
    }

    @Test
    fun `a page the Mac already pinned is found wherever it sits`() {
        val inner = ViewPinnedSection.Group(ViewPinnedGroup(key = "g2", name = "In", icon = null, color = null, items = listOf(ViewPinnedSection.Tab(tab("deep")))))
        val pinned = ViewPinned(
            tiles = listOf(ViewPinnedTile(tab = tab("tile"), folder = listOf(tab("tile"), tab("folded")))),
            sections = listOf(ViewPinnedSection.Tab(tab("row")), ViewPinnedSection.Group(ViewPinnedGroup(key = "g", name = "Out", icon = null, color = null, items = listOf(inner)))),
        )
        val profiles = listOf(profile("home", "home", pinned), profile("read", "home"))
        listOf("tile", "folded", "row", "deep").forEach { assertEquals(it, syncedTwin(pin("home", PinPlace.PINNED, it), "home", profiles)) }
        assertNull(syncedTwin(pin("home", PinPlace.PINNED, "other"), "home", profiles))
        assertNull(syncedTwin(pin("read", PinPlace.PINNED, "row"), "read", profiles))
    }

    @Test
    fun `a pin leaves the phone's own list only once it has a shared key`() = runBlocking {
        val pins = PhonePins(null) {}
        val kept = pins.pin("home", PinPlace.PINNED, "Offline", "https://offline.example/", null)
        val sent = pins.pin("home", PinPlace.PINNED, "News", "https://news.example/", null)
        val moves = mutableListOf<Pair<String, String>>()
        pins.share(keyFor = { if (it.key == sent) "mac-1" else null }, moved = { own, key -> moves += own to key })
        assertEquals(listOf(kept), pins.all.value.map { it.key })
        assertEquals(listOf(sent to "mac-1"), moves)
    }
}
