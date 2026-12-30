package com.ardia.android.spaces

import com.ardia.mobile.PinPlace
import com.ardia.mobile.ViewPinnedSection
import com.ardia.mobile.ViewProfile

fun syncedHome(pin: PhonePin, synced: List<ViewProfile>, lineup: Lineup): String? {
    synced.firstOrNull { it.syncId == pin.spaceId }?.let { return it.syncId }
    if (pin.place != PinPlace.FAVORITES) return null
    val owner = lineup.space(pin.spaceId)?.profileId ?: return null
    return synced.firstOrNull { it.loginsOwner.ifEmpty { it.syncId } == owner }?.syncId
}

fun syncedTwin(pin: PhonePin, target: String, synced: List<ViewProfile>): String? {
    val pinned = synced.firstOrNull { it.syncId == target }?.pinned ?: return null
    fun find(section: ViewPinnedSection): String? = when (section) {
        is ViewPinnedSection.Tab -> section.v1.key.takeIf { section.v1.url == pin.url }
        is ViewPinnedSection.Group -> section.v1.items.firstNotNullOfOrNull(::find)
    }
    return pinned.tiles.firstNotNullOfOrNull { tile -> (listOf(tile.tab) + tile.folder.orEmpty()).firstOrNull { it.url == pin.url }?.key }
        ?: pinned.sections.firstNotNullOfOrNull(::find)
}
