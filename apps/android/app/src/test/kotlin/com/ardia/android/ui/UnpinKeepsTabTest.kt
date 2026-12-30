package com.ardia.android.ui

import com.ardia.mobile.Core
import com.ardia.mobile.CoreConfig
import com.ardia.mobile.OpenRequest
import com.ardia.mobile.Tab
import com.ardia.mobile.TabAction
import com.ardia.mobile.TabOrigin
import com.ardia.mobile.TabSpaces
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class UnpinKeepsTabTest {
    @get:Rule
    val folder = TemporaryFolder()

    private lateinit var core: Core
    private val tabs by lazy { core.tabs() }
    private val link = SideLink("pin-site", "Site", "https://site.example/", null)

    @Before
    fun openCore() {
        val config = CoreConfig(
            dataDir = File(folder.root, "core").absolutePath,
            appGroupDir = File(folder.root, "group").apply { mkdirs() }.absolutePath,
            legacyExpoDb = null,
            workerThreads = 2u,
            checkIntegrity = true,
        )
        core = runBlocking { Core.open(config) }
        tabs.setSpaces(TabSpaces(current = "home", defaultId = "home", known = listOf("home", "work")))
    }

    @After
    fun closeCore() = runBlocking { core.shutdown() }

    private fun apply(request: OpenRequest): Tab = checkNotNull(tabs.apply(TabAction.Open(request), System.currentTimeMillis()).opened)

    private fun open(url: String, spaceId: String, pinnedKey: String? = null): Tab = apply(
        OpenRequest(url = url, title = null, origin = TabOrigin.TYPED, isPrivate = false, after = null, selecting = true, spaceId = spaceId, received = null, pinnedKey = pinnedKey),
    )

    private fun line(space: String) = tabs.snapshot().open.filter { it.spaceId == space }

    private fun rows(space: String, pins: Set<String>) = sideCells(line(space), emptyList(), pins).map { (it as SideCell.Open).tab.url }

    private fun unpin(space: String, pinsLeft: Set<String> = emptySet()) {
        unpinnedPage(link, line(space), pinsLeft + link.key, space, tabs.snapshot().selectedId)?.let(::apply)
    }

    @Test
    fun aPinThatWasNeverOpenedStaysAsAnOrdinaryTab() {
        val current = open("https://current.example/", "home")
        unpin("home")
        assertEquals(listOf(current.url, link.url), rows("home", emptySet()))
        assertEquals("Site", line("home").last().title)
        assertNull(line("home").last().pinnedKey)
        assertEquals(current.id, tabs.snapshot().selectedId)
    }

    @Test
    fun theUnpinnedTabStandsRightAfterTheOneOnScreen() {
        val current = open("https://current.example/", "home")
        open("https://later.example/", "home")
        tabs.apply(TabAction.Select(current.id), System.currentTimeMillis())
        unpin("home")
        assertEquals(listOf(current.url, link.url, "https://later.example/"), rows("home", emptySet()))
    }

    @Test
    fun theTabStaysInTheSpaceItWasPinnedIn() {
        open("https://work.example/", "work")
        val current = open("https://current.example/", "home")
        unpin("work")
        assertEquals(listOf("https://work.example/", link.url), rows("work", emptySet()))
        assertEquals(listOf(current.url), rows("home", emptySet()))
    }

    @Test
    fun anEmptySpaceKeepsTheTabToo() {
        open("https://current.example/", "home")
        unpin("work")
        assertEquals(listOf(link.url), rows("work", emptySet()))
    }

    @Test
    fun anOpenPinIsNotOpenedTwice() {
        open("https://site.example/inside", "home", pinnedKey = link.key)
        unpin("home")
        assertEquals(listOf("https://site.example/inside"), rows("home", emptySet()))
    }

    @Test
    fun aLooseTabWithTheSamePageIsEnough() {
        open(link.url, "home")
        unpin("home")
        assertEquals(listOf(link.url), rows("home", emptySet()))
    }

    @Test
    fun aTabBehindAnotherPinDoesNotHideTheUnpinnedOne() {
        open(link.url, "home", pinnedKey = "pin-other")
        unpin("home", pinsLeft = setOf("pin-other"))
        assertEquals(listOf(link.url), rows("home", setOf("pin-other")))
    }

    @Test
    fun aLinkThePhoneCannotOpenLeavesNoTab() {
        assertNull(unpinnedPage(link.copy(url = "ardia://settings"), emptyList(), emptySet(), "home", null))
    }
}
