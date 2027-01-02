package com.ardia.android.spaces

import com.ardia.mobile.ViewPinned
import com.ardia.mobile.ViewProfile
import org.json.JSONArray
import org.json.JSONObject

data class PhoneProfile(val id: String, val name: String, val color: String)

data class PhoneSpace(val id: String, val profileId: String, val name: String, val color: String, val icon: String, val place: String = id)

data class SyncedPerson(val name: String, val color: String?)

data class SyncedSpace(
    val id: String,
    val owner: String,
    val name: String,
    val color: String?,
    val icon: String?,
    val isDefault: Boolean,
    val place: String = id,
    val isFront: Boolean = false,
    val person: SyncedPerson? = null,
) {
    companion object {
        fun of(profile: ViewProfile): SyncedSpace = SyncedSpace(
            id = profile.syncId,
            owner = profile.loginsOwner.ifEmpty { profile.syncId },
            name = profile.name,
            color = profile.color,
            icon = profile.icon,
            isDefault = profile.isDefault,
            place = profile.space ?: profile.syncId,
            isFront = profile.isFront,
            person = profile.person?.let { SyncedPerson(it.name, it.color) },
        )
    }
}

data class SpaceRules(val tabsFollow: Boolean = false, val lookFollows: Boolean = true)

data class SpaceBook(
    val profiles: List<PhoneProfile> = listOf(home),
    val spaces: List<PhoneSpace> = listOf(homeSpace),
    val synced: List<SyncedSpace> = emptyList(),
    val fronts: Map<String, String> = emptyMap(),
    val current: String? = null,
    val rules: SpaceRules = SpaceRules(),
    val syncedOwners: Set<String> = emptySet(),
) {
    val defaultOwner: String? get() = (synced.firstOrNull { it.isDefault } ?: synced.firstOrNull())?.owner

    companion object {
        const val HOME_PROFILE = "phone-home"
        const val HOME_SPACE = "phone-home-space"
        const val MOST_NAME = 40
        val home = PhoneProfile(HOME_PROFILE, "Personal", "plum")
        val homeSpace = PhoneSpace(HOME_SPACE, HOME_PROFILE, "Home", "plum", "star.fill")
    }
}

data class BarSpace(val id: String, val profileId: String, val name: String, val color: String?, val icon: String?, val onPhone: Boolean, val place: String = id)

data class BarProfile(val id: String, val name: String, val color: String?, val onPhone: Boolean, val spaces: List<BarSpace>)

data class Lineup(val profiles: List<BarProfile>, val spaces: List<BarSpace>, val line: List<BarSpace>, val defaultSpace: String, val sharedLogins: String) {
    fun space(id: String?): BarSpace? = spaces.firstOrNull { it.id == id }

    fun holding(id: String?): BarSpace = space(id) ?: space(defaultSpace) ?: spaces.first()

    fun profileOf(spaceId: String?): BarProfile = holding(spaceId).let { space -> profiles.first { it.id == space.profileId } }

    fun membersOf(place: String): List<BarSpace> = spaces.filter { it.place == place }

    fun frontOf(place: String): BarSpace? = line.firstOrNull { it.place == place }

    fun memberFor(place: String, profileId: String): BarSpace? = spaces.firstOrNull { it.place == place && it.profileId == profileId }

    fun lineShowing(space: BarSpace): List<BarSpace> = line.map { if (it.place == space.place) space else it }

    fun isEditable(space: BarSpace): Boolean = membersOf(space.place).all { it.onPhone }

    fun canDelete(space: BarSpace): Boolean = isEditable(space) && space(SpaceBook.HOME_SPACE)?.place != space.place && line.size > 1

    fun webProfileOf(spaceId: String?): String? = holding(spaceId).profileId.takeIf { it != sharedLogins && it != SpaceBook.HOME_PROFILE }
}

fun lineupOf(book: SpaceBook): Lineup {
    val alone = book.synced.isEmpty()
    val people = book.synced.groupBy { it.owner }.map { (owner, spaces) ->
        val named = spaces.firstOrNull { it.id == owner } ?: spaces.first()
        val person = spaces.firstNotNullOfOrNull { it.person }
        val name = person?.name ?: if (owner == book.defaultOwner) SpaceBook.home.name else named.name
        BarProfile(owner, name, person?.color ?: named.color, onPhone = false, emptyList())
    } + book.profiles.filter { alone || it.id != SpaceBook.HOME_PROFILE }.map { BarProfile(it.id, it.name, it.color, onPhone = true, emptyList()) }
    if (people.isEmpty()) return lineupOf(SpaceBook())
    val spaces = book.synced.map { BarSpace(it.id, it.owner, it.name, it.color, it.icon, onPhone = false, it.place) } + phoneMembers(book, people.map { it.id }.toSet(), alone)
    if (spaces.isEmpty()) return lineupOf(SpaceBook())
    val line = spaces.groupBy { it.place }.map { (place, members) ->
        val chosen = book.fronts[place] ?: book.synced.firstOrNull { it.place == place && it.isFront }?.id
        members.firstOrNull { it.id == chosen } ?: members.first()
    }
    return Lineup(
        profiles = people.map { profile -> profile.copy(spaces = spaces.filter { it.profileId == profile.id }) },
        spaces = spaces,
        line = line,
        defaultSpace = book.synced.firstOrNull { it.isDefault }?.id ?: spaces.first().id,
        sharedLogins = book.defaultOwner ?: SpaceBook.HOME_PROFILE,
    )
}

private fun phoneMembers(book: SpaceBook, profiles: Set<String>, alone: Boolean): List<BarSpace> {
    val stranger = book.defaultOwner ?: SpaceBook.HOME_PROFILE.takeIf { it in profiles } ?: profiles.first()
    val taken = book.synced.mapTo(HashSet()) { it.place to it.owner }
    val (known, strays) = book.spaces.filter { alone || it.id != SpaceBook.HOME_SPACE }.partition { it.profileId in profiles }
    return (known + strays.map { it.copy(profileId = stranger) }).filter { taken.add(it.place to it.profileId) }.map { space ->
        val siblings = book.synced.filter { it.place == space.place }
        val look = (siblings.firstOrNull { it.isFront } ?: siblings.firstOrNull())?.takeIf { book.rules.lookFollows }
        if (look == null) {
            BarSpace(space.id, space.profileId, space.name, space.color, space.icon, onPhone = true, space.place)
        } else {
            BarSpace(space.id, space.profileId, look.name, look.color, look.icon, onPhone = true, space.place)
        }
    }
}

fun SpaceBook.entering(space: BarSpace): SpaceBook = copy(current = space.id, fronts = fronts + (space.place to space.id))

fun SpaceBook.without(gone: Set<String>): SpaceBook = copy(
    spaces = spaces.filterNot { it.id in gone },
    fronts = fronts.filterValues { it !in gone },
    current = current.takeIf { it !in gone },
)

fun SpaceBook.withoutProfile(profileId: String): SpaceBook =
    without(spaces.filter { it.profileId == profileId }.map { it.id }.toSet()).let { book -> book.copy(profiles = book.profiles.filterNot { it.id == profileId }) }

data class NotedSpaces(val book: SpaceBook, val joined: Map<String, String>, val chosen: Map<String, String>)

fun SpaceBook.noting(next: List<SyncedSpace>, rules: SpaceRules): NotedSpaces {
    val placeOf = next.associate { it.id to it.place }
    val settled = spaces.map { it.copy(place = placeOf[it.place] ?: it.place) }
    val joined = settled.mapNotNull { mine -> next.firstOrNull { it.place == mine.place && it.owner == mine.profileId }?.let { mine.id to it.id } }.toMap()
    val before = synced.filter { it.isFront }.map { it.id }.toSet()
    val chosen = next.filter { it.isFront && it.id !in before && it.id !in joined.values }.associate { it.place to it.id }
    val book = copy(
        spaces = settled.filter { it.id !in joined },
        synced = next,
        fronts = fronts.entries.associate { (place, member) -> (placeOf[place] ?: place) to (joined[member] ?: member) },
        current = joined[current] ?: current,
        rules = rules,
        syncedOwners = syncedOwners + next.map { it.owner },
    )
    return NotedSpaces(book, joined, chosen)
}

fun BarSpace.asViewProfile(sibling: ViewProfile? = null): ViewProfile = ViewProfile(
    syncId = id,
    name = name,
    color = color,
    icon = icon,
    isDefault = false,
    theme = sibling?.theme,
    sendTargets = emptyList(),
    deviceTabs = emptyList(),
    pinned = ViewPinned(emptyList(), emptyList()),
    bookmarks = emptyList(),
    history = emptyList(),
    loginsOwner = profileId,
    space = place.takeIf { it != id },
    isFront = false,
    person = null,
)

fun shownSpaces(lineup: Lineup, synced: List<ViewProfile>): List<ViewProfile> {
    if (synced.isEmpty() && lineup.spaces.none { it.onPhone && it.id != SpaceBook.HOME_SPACE }) return synced
    val byId = synced.associateBy { it.syncId }
    return lineup.line.map { space -> byId[space.id] ?: space.asViewProfile(synced.firstOrNull { (it.space ?: it.syncId) == space.place }) }
}

object SpaceBookFile {
    fun write(book: SpaceBook): String = JSONObject()
        .put("profiles", JSONArray(book.profiles.map { JSONObject().put("id", it.id).put("name", it.name).put("color", it.color) }))
        .put("spaces", JSONArray(book.spaces.map { JSONObject().put("id", it.id).put("profile", it.profileId).put("name", it.name).put("color", it.color).put("icon", it.icon).put("place", it.place) }))
        .put("synced", JSONArray(book.synced.map(::written)))
        .put("fronts", JSONObject(book.fronts))
        .put("tabsFollow", book.rules.tabsFollow)
        .put("lookFollows", book.rules.lookFollows)
        .put("syncedOwners", JSONArray(book.syncedOwners))
        .putOpt("current", book.current)
        .toString()

    private fun written(space: SyncedSpace): JSONObject = JSONObject()
        .put("id", space.id).put("owner", space.owner).put("name", space.name)
        .putOpt("color", space.color).putOpt("icon", space.icon).put("default", space.isDefault)
        .put("place", space.place).put("front", space.isFront)
        .putOpt("person", space.person?.name).putOpt("personColor", space.person?.color)

    fun read(text: String?): SpaceBook {
        val json = text?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return SpaceBook()
        val profiles = json.items("profiles").mapNotNull { one ->
            PhoneProfile(one.words("id") ?: return@mapNotNull null, one.words("name") ?: return@mapNotNull null, one.words("color") ?: SpaceBook.home.color)
        }
        val spaces = json.items("spaces").mapNotNull { one ->
            val id = one.words("id") ?: return@mapNotNull null
            PhoneSpace(
                id,
                one.words("profile") ?: return@mapNotNull null,
                one.words("name") ?: return@mapNotNull null,
                one.words("color") ?: SpaceBook.homeSpace.color,
                one.words("icon") ?: SpaceBook.homeSpace.icon,
                one.words("place") ?: id,
            )
        }
        val synced = json.items("synced").mapNotNull { one ->
            val id = one.words("id") ?: return@mapNotNull null
            SyncedSpace(
                id, one.words("owner") ?: id, one.words("name").orEmpty(), one.words("color"), one.words("icon"), one.optBoolean("default"),
                one.words("place") ?: id, one.optBoolean("front"), one.words("person")?.let { SyncedPerson(it, one.words("personColor")) },
            )
        }
        val fronts = json.optJSONObject("fronts")
        val owners = json.optJSONArray("syncedOwners")
        return SpaceBook(
            profiles = profiles.ifEmpty { listOf(SpaceBook.home) },
            spaces = spaces.ifEmpty { listOf(SpaceBook.homeSpace) },
            synced = synced,
            fronts = fronts?.keys()?.asSequence()?.associateWith { fronts.optString(it) }.orEmpty(),
            current = json.words("current"),
            rules = SpaceRules(json.optBoolean("tabsFollow", false), json.optBoolean("lookFollows", true)),
            syncedOwners = owners?.let { list -> (0 until list.length()).map(list::optString).toSet() }.orEmpty() + synced.map { it.owner },
        )
    }

    private fun JSONObject.items(key: String): List<JSONObject> = optJSONArray(key)?.let { list -> (0 until list.length()).mapNotNull(list::optJSONObject) }.orEmpty()

    private fun JSONObject.words(key: String): String? = if (isNull(key)) null else optString(key).ifBlank { null }
}
