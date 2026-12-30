package com.ardia.android.spaces

import com.ardia.mobile.PinPlace
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SpaceBookTest {
    private val mac = listOf(
        SyncedSpace("home", "home", "Home", "plum", "house.fill", true),
        SyncedSpace("read", "home", "Reading", "green", null, false),
        SyncedSpace("work", "work", "Work", "blue", null, false),
    )
    private val school = PhoneProfile("school", "School", "yellow")
    private val notes = PhoneSpace("notes", "school", "Notes", "yellow", "star.fill")

    @Test
    fun `a phone without sync has one profile with one space`() {
        val lineup = lineupOf(SpaceBook())
        assertEquals(listOf("Personal"), lineup.profiles.map { it.name })
        assertEquals(SpaceBook.HOME_SPACE, lineup.defaultSpace)
    }

    @Test
    fun `spaces that share logins sit in one profile`() {
        val lineup = lineupOf(SpaceBook(synced = mac))
        assertEquals(listOf(listOf("home", "read"), listOf("work")), lineup.profiles.map { one -> one.spaces.map { it.id } })
        assertEquals("home", lineup.defaultSpace)
    }

    @Test
    fun `phone profiles follow the Mac's and the phone's first space gives way`() {
        val lineup = lineupOf(SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes, mac))
        assertEquals(listOf("home", "work", "school"), lineup.profiles.map { it.id })
        assertNull(lineup.space(SpaceBook.HOME_SPACE))
    }

    @Test
    fun `a phone space whose Mac profile is gone stays reachable`() {
        val kept = notes.copy(profileId = "work")
        val lineup = lineupOf(SpaceBook(spaces = SpaceBook().spaces + kept))
        assertEquals(listOf(SpaceBook.HOME_SPACE, "notes"), lineup.profiles.single().spaces.map { it.id })
    }

    private val shared = listOf(
        SyncedSpace("main", "main", "MAIN", "plum", "house.fill", true, isFront = true, person = SyncedPerson("Ada", "blue")),
        SyncedSpace("work", "work", "Work", "blue", null, false, person = SyncedPerson("Max", null)),
        SyncedSpace("main-max", "work", "MAIN", "plum", "house.fill", false, place = "main"),
    )

    @Test
    fun `a space with two profiles is one space and shows one of them`() {
        val lineup = lineupOf(SpaceBook(synced = shared))
        assertEquals(listOf("main", "work"), lineup.line.map { it.id })
        assertEquals(listOf("Ada", "Max"), lineup.profiles.map { it.name })
        val switched = SpaceBook(synced = shared).entering(lineup.memberFor("main", "work")!!)
        assertEquals(listOf("main-max", "work"), lineupOf(switched).line.map { it.id })
        assertEquals("main-max", switched.current)
    }

    @Test
    fun `the default profile without a name is called Personal`() {
        assertEquals(listOf("Personal", "Work"), lineupOf(SpaceBook(synced = mac)).profiles.map { it.name })
    }

    @Test
    fun `a profile the phone puts in a synced space wears that space's look`() {
        val member = PhoneSpace("mine", "school", "old", "red", "star.fill", place = "main")
        val book = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + member, shared)
        val shown = lineupOf(book).space("mine")!!
        assertEquals(listOf("MAIN", "plum", "house.fill"), listOf(shown.name, shown.color, shown.icon))
        assertFalse(lineupOf(book).isEditable(shown))
        assertEquals("old", lineupOf(book.copy(rules = SpaceRules(lookFollows = false))).space("mine")!!.name)
    }

    @Test
    fun `the computer's member takes the place of the one the phone made`() {
        val waiting = PhoneSpace("mine", "main", "Work", "blue", "star.fill", place = "work")
        val book = SpaceBook(spaces = SpaceBook().spaces + waiting, synced = shared).let { it.entering(lineupOf(it).space("mine")!!) }
        val arrived = SyncedSpace("work-ada", "main", "Work", "blue", null, false, place = "work", isFront = true)
        val noted = book.noting(shared + arrived, SpaceRules())
        assertEquals(mapOf("mine" to "work-ada"), noted.joined)
        assertEquals("work-ada", noted.book.current)
        assertEquals("work-ada", noted.book.fronts["work"])
        assertEquals(listOf(SpaceBook.HOME_SPACE), noted.book.spaces.map { it.id })
        assertTrue(noted.chosen.isEmpty())
    }

    @Test
    fun `only a new choice on the computer moves the phone`() {
        val book = SpaceBook(synced = shared).let { it.entering(lineupOf(it).space("main-max")!!) }
        assertTrue(book.noting(shared, SpaceRules()).chosen.isEmpty())
        val turned = shared.map { it.copy(isFront = it.id == "main-max") }
        assertEquals(mapOf("main" to "main-max"), book.noting(turned, SpaceRules()).chosen)
    }

    @Test
    fun `phone members keep their space when the computer starts telling places`() {
        val guessed = listOf(shared[0], shared[1], shared[2].copy(id = "a", place = "a"), SyncedSpace("b", "main", "Read", null, null, false, place = "a"))
        val told = guessed.map { if (it.place == "a") it.copy(place = "b") else it }
        val member = PhoneSpace("mine", "school", "Read", "red", "star.fill", place = "a")
        val noted = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + member, guessed, mapOf("a" to "mine")).noting(told, SpaceRules())
        assertEquals("b", noted.book.spaces.last().place)
        assertEquals("mine", noted.book.fronts["b"])
    }

    @Test
    fun `favourites stay with the person when a space goes`() {
        val pins = PhonePins(null) {}
        pins.pin("gone", PinPlace.FAVORITES, "A", "https://a.test/", null)
        pins.pin("gone", PinPlace.PINNED, "B", "https://b.test/", null)
        pins.dropSpaces(setOf("gone"), mapOf("gone" to "kept"))
        assertEquals(listOf("kept" to "https://a.test/"), pins.all.value.map { it.spaceId to it.url })
    }

    @Test
    fun `pinned tabs follow a page list and keep the pins they already have`() {
        val pins = PhonePins(null) {}
        val kept = pins.pin("space", PinPlace.PINNED, "A", "https://a.test/", null)
        pins.pin("space", PinPlace.PINNED, "Old", "https://old.test/", null)
        pins.follow("space", listOf(PagePin("B", "https://b.test/", null), PagePin("A", "https://a.test/", null)))
        assertEquals(listOf("https://b.test/", "https://a.test/"), pins.pinnedIn("space").map { it.url })
        assertEquals(kept, pins.pinnedIn("space").last().key)
    }

    @Test
    fun `tabs with an unknown space belong to the default one`() {
        val lineup = lineupOf(SpaceBook(synced = mac))
        assertEquals("home", lineup.holding(null).id)
        assertEquals("home", lineup.holding("gone").id)
    }

    @Test
    fun `every profile but the default one keeps its own logins`() {
        val lineup = lineupOf(SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes, mac))
        assertEquals("school", lineup.webProfileOf("notes"))
        assertEquals("work", lineup.webProfileOf("work"))
        assertNull(lineup.webProfileOf("read"))
        assertNull(lineupOf(SpaceBook()).webProfileOf(null))
    }

    @Test
    fun `logins of a synced profile are remembered after sync stops`() {
        val book = SpaceBook().noting(mac, SpaceRules()).book.noting(emptyList(), SpaceRules()).book
        assertEquals(setOf("home", "work"), book.syncedOwners)
    }

    @Test
    fun `deleting a profile takes its members along and leaves the space to the others`() {
        val member = PhoneSpace("mine", "school", "Home", "plum", "star.fill", place = SpaceBook.HOME_SPACE)
        val book = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes + member, fronts = mapOf(SpaceBook.HOME_SPACE to "mine"), current = "mine")
        val after = book.withoutProfile("school")
        assertEquals(SpaceBook(), after)
        assertEquals(listOf(SpaceBook.HOME_SPACE), lineupOf(after).line.map { it.id })
    }

    @Test
    fun `the phone's first space can go once the computer brings its own`() {
        val copy = PhoneSpace("copy", "school", "Home", "plum", "star.fill", place = SpaceBook.HOME_SPACE)
        val book = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes + copy)
        val alone = lineupOf(book)
        assertFalse(alone.canDelete(alone.holding("copy")))
        assertTrue(alone.canDelete(alone.holding("notes")))
        val synced = lineupOf(book.copy(synced = mac))
        assertTrue(synced.canDelete(synced.holding("copy")))
        assertFalse(synced.canDelete(synced.holding("home")))
        val after = book.copy(synced = mac).without(setOf("copy"))
        assertEquals(listOf("home", "read", "work", "notes"), lineupOf(after).line.map { it.id })
        assertEquals(listOf(SpaceBook.HOME_SPACE, "notes"), lineupOf(after.copy(synced = emptyList())).line.map { it.id })
    }

    @Test
    fun `the book survives a round trip and damage`() {
        val book = SpaceBook(
            SpaceBook().profiles + school, SpaceBook().spaces + notes + notes.copy(id = "twin", place = "main"), shared,
            mapOf("notes" to "notes"), "notes", SpaceRules(tabsFollow = true, lookFollows = false), setOf("main", "work", "past"),
        )
        assertEquals(book, SpaceBookFile.read(SpaceBookFile.write(book)))
        assertEquals(SpaceBook(), SpaceBookFile.read("{broken"))
        assertEquals(SpaceBook(), SpaceBookFile.read(null))
    }

    @Test
    fun `the start page keeps the Mac's own spaces until the phone adds one`() {
        assertTrue(shownSpaces(lineupOf(SpaceBook()), emptyList()).isEmpty())
        val mixed = shownSpaces(lineupOf(SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes)), emptyList())
        assertEquals(listOf(SpaceBook.HOME_SPACE, "notes"), mixed.map { it.syncId })
    }
}
