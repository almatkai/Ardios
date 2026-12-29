package com.ardia.android.spaces

import android.content.Context
import com.ardia.android.core.CoreStore
import com.ardia.mobile.TabAction
import com.ardia.mobile.TabSpaces
import java.util.UUID
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class SpaceKeeper(private val store: CoreStore, saved: String?, private val save: (String) -> Unit) {
    private val bookState = MutableStateFlow(SpaceBookFile.read(saved))
    val book: StateFlow<SpaceBook> = bookState.asStateFlow()

    private val lineupState = MutableStateFlow(lineupOf(bookState.value))
    val lineup: StateFlow<Lineup> = lineupState.asStateFlow()

    val current: BarSpace get() = lineupState.value.holding(store.snapshot.value.spaces.current ?: bookState.value.current)

    fun start() {
        val lineup = lineupState.value
        val selected = store.snapshot.value.let { snapshot -> snapshot.open.firstOrNull { it.id == snapshot.selectedId } }
        val opening = if (selected != null) lineup.holding(selected.spaceId) else lineup.holding(bookState.value.current)
        enter(opening.id)
    }

    private val awaitedState = MutableStateFlow<String?>(null)
    val awaited: StateFlow<String?> = awaitedState.asStateFlow()

    var tellProfile: (place: String, profileId: String) -> Unit = { _, _ -> }

    fun noteSynced(synced: List<SyncedSpace>, rules: SpaceRules): Map<String, String> {
        val before = bookState.value
        if (synced == before.synced && rules == before.rules) return emptyMap()
        val here = current
        val pending = awaitedState.value
        val noted = before.noting(synced, rules)
        noted.joined.forEach { (from, to) ->
            val tabs = store.snapshot.value.open.filter { it.spaceId == from }.map { it.id }
            if (tabs.isNotEmpty()) store.apply(TabAction.MoveTabsToSpace(tabs, to))
        }
        change { noted.book }
        val lineup = lineupState.value
        val stays = lineup.space(noted.joined[here.id] ?: here.id) ?: lineup.frontOf(here.place) ?: lineup.holding(null)
        val asked = (noted.chosen[stays.place] ?: pending)?.takeIf { it != stays.id && lineup.space(it)?.place == stays.place }
        change { it.copy(fronts = it.fronts + (noted.chosen - stays.place)) }
        enter(stays.id)
        if (asked != null) awaitedState.value = asked
        return noted.joined
    }

    fun enter(id: String): Boolean {
        val lineup = lineupState.value
        val space = lineup.space(id) ?: return false
        val waiting = awaitedState.value?.let(lineup::space)?.takeIf { it.place != space.place }
        awaitedState.value = null
        change { book -> (if (waiting == null) book else book.entering(waiting)).entering(space) }
        runCatching { store.tabs.setSpaces(TabSpaces(current = space.id, defaultId = lineup.defaultSpace, known = lineup.spaces.map { it.id })) }
        store.refreshTabs()
        return true
    }

    fun memberFor(place: BarSpace, profileId: String): BarSpace {
        lineupState.value.memberFor(place.place, profileId)?.let { return it }
        val id = SPACE_PREFIX + UUID.randomUUID()
        change { it.copy(spaces = it.spaces + PhoneSpace(id, profileId, place.name, place.color ?: SpaceBook.homeSpace.color, place.icon ?: SpaceBook.homeSpace.icon, place.place)) }
        return lineupState.value.holding(id)
    }

    fun tell(space: BarSpace) {
        val synced = bookState.value.synced
        if (synced.any { it.place == space.place } && synced.any { it.owner == space.profileId }) tellProfile(space.place, space.profileId)
    }

    fun webProfileOf(spaceId: String?): String? = lineupState.value.webProfileOf(spaceId)

    fun keptWebProfiles(): Set<String> = bookState.value.let { book -> book.profiles.map { it.id }.toSet() + book.syncedOwners }

    fun frontAt(id: String): String? = lineupState.value.let { lineup -> lineup.space(id)?.let { lineup.frontOf(it.place) }?.id }

    fun nameOf(id: String): String? = lineupState.value.space(id)?.name?.ifBlank { null }

    fun createSpace(name: String, color: String, icon: String, profileId: String = current.profileId): String {
        val id = SPACE_PREFIX + UUID.randomUUID()
        change { it.copy(spaces = it.spaces + PhoneSpace(id, profileId, tidy(name, "Space"), color, icon)) }
        return id
    }

    fun createProfile(name: String, color: String): String {
        val id = UUID.randomUUID().toString()
        change { it.copy(profiles = it.profiles + PhoneProfile(id, tidy(name, "Profile"), color)) }
        return id
    }

    fun changeSpace(space: BarSpace, name: String, color: String, icon: String) = change { book ->
        val changed = if (book.rules.lookFollows) lineupState.value.membersOf(space.place).map { it.id }.toSet() else setOf(space.id)
        book.copy(spaces = book.spaces.map { if (it.id in changed) it.copy(name = tidy(name, it.name), color = color, icon = icon) else it })
    }

    fun changeProfile(id: String, name: String, color: String) =
        change { book -> book.copy(profiles = book.profiles.map { if (it.id == id) it.copy(name = tidy(name, it.name), color = color) else it }) }

    fun canDelete(space: BarSpace): Boolean =
        lineupState.value.let { it.isEditable(space) && space.place != SpaceBook.HOME_SPACE && it.line.size > 1 }

    fun canDelete(profile: BarProfile): Boolean = profile.onPhone && profile.id != SpaceBook.HOME_PROFILE

    fun membersOf(space: BarSpace): Set<String> = lineupState.value.membersOf(space.place).map { it.id }.toSet()

    fun deleteSpace(space: BarSpace): List<String> {
        if (!canDelete(space)) return emptyList()
        val gone = membersOf(space)
        return leave(gone) { it.without(gone) }
    }

    fun deleteProfile(profile: BarProfile): List<String> {
        if (!canDelete(profile)) return emptyList()
        return leave(profile.spaces.map { it.id }.toSet()) { it.withoutProfile(profile.id) }
    }

    private fun leave(gone: Set<String>, edit: (SpaceBook) -> SpaceBook): List<String> {
        val here = current
        val lineup = lineupState.value
        val tabs = tabsIn(gone)
        val at = lineup.line.indexOfFirst { it.place == here.place }
        val next = if (here.id !in gone) here else {
            lineup.spaces.firstOrNull { it.place == here.place && it.id !in gone }
                ?: (lineup.line.drop(at + 1) + lineup.line.take(at).asReversed()).firstOrNull { it.id !in gone }
                ?: lineup.spaces.first { it.id !in gone }
        }
        enter(next.id)
        tabs.forEach { store.apply(TabAction.Close(it)) }
        change(edit)
        enter(next.id)
        return tabs
    }

    fun tabsIn(spaces: Set<String>): List<String> {
        val lineup = lineupState.value
        return store.snapshot.value.open.filter { !it.isPrivate && lineup.holding(it.spaceId).id in spaces }.map { it.id }
    }

    private fun tidy(name: String, fallback: String): String = name.trim().take(SpaceBook.MOST_NAME).ifEmpty { fallback }

    private fun change(edit: (SpaceBook) -> SpaceBook) {
        val next = edit(bookState.value)
        if (next == bookState.value) return
        bookState.value = next
        lineupState.value = lineupOf(next)
        save(SpaceBookFile.write(next))
    }

    companion object {
        internal const val PREFERENCES = "ardia.spaces"
        private const val KEY = "book"
        private const val SPACE_PREFIX = "phone-space-"

        fun live(context: Context, store: CoreStore): SpaceKeeper {
            val file = context.applicationContext.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
            return SpaceKeeper(store, file.getString(KEY, null)) { file.edit().putString(KEY, it).apply() }
        }
    }
}
