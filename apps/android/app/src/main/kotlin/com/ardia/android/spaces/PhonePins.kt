package com.ardia.android.spaces

import android.content.Context
import com.ardia.mobile.PinPlace
import java.util.UUID
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject

data class PhonePin(val key: String, val spaceId: String, val place: PinPlace, val title: String, val url: String, val icon: String?)

data class PagePin(val title: String, val url: String, val icon: String?)

class PhonePins(saved: String?, private val save: (String) -> Unit) {
    private val state = MutableStateFlow(read(saved))
    val all: StateFlow<List<PhonePin>> = state.asStateFlow()

    fun pin(spaceId: String, place: PinPlace, title: String, url: String, icon: String?): String {
        state.value.firstOrNull { it.spaceId == spaceId && it.url == url }?.let {
            move(it.key, place)
            return it.key
        }
        val key = PREFIX + UUID.randomUUID()
        put(state.value + PhonePin(key, spaceId, place, title, url, icon))
        return key
    }

    fun move(key: String, place: PinPlace) {
        val pin = state.value.firstOrNull { it.key == key && it.place != place } ?: return
        put(state.value - pin + pin.copy(place = place))
    }

    fun unpin(key: String) = put(state.value.filter { it.key != key })

    suspend fun share(keyFor: suspend (PhonePin) -> String?, moved: (String, String) -> Unit) {
        state.value.map { it.key }.forEach { own ->
            val pin = state.value.firstOrNull { it.key == own } ?: return@forEach
            val key = keyFor(pin) ?: return@forEach
            moved(own, key)
            unpin(own)
        }
    }

    fun dropSpaces(gone: Set<String>, heirs: Map<String, String> = emptyMap()) = put(
        state.value.mapNotNull { pin ->
            if (pin.spaceId !in gone) pin else heirs[pin.spaceId]?.takeIf { pin.place == PinPlace.FAVORITES }?.let { pin.copy(spaceId = it) }
        },
    )

    fun join(spaces: Map<String, String>) {
        if (spaces.isNotEmpty()) put(state.value.map { pin -> spaces[pin.spaceId]?.let { pin.copy(spaceId = it) } ?: pin })
    }

    fun pinnedIn(spaceId: String): List<PhonePin> = state.value.filter { it.spaceId == spaceId && it.place == PinPlace.PINNED }

    fun follow(spaceId: String, wanted: List<PagePin>) {
        val own = pinnedIn(spaceId).toMutableList()
        val next = wanted.map { page ->
            own.firstOrNull { it.url == page.url }?.also(own::remove) ?: PhonePin(PREFIX + UUID.randomUUID(), spaceId, PinPlace.PINNED, page.title, page.url, page.icon)
        }
        put(state.value.filterNot { it.spaceId == spaceId && it.place == PinPlace.PINNED } + next)
    }

    private fun put(next: List<PhonePin>) {
        if (next == state.value) return
        state.value = next
        save(write(next))
    }

    companion object {
        private const val PREFIX = "phone-"
        const val FILE = "ardia.phonePins"
        private const val KEY = "pins"

        fun isPhonePin(key: String): Boolean = key.startsWith(PREFIX)

        fun live(context: Context): PhonePins {
            val file = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)
            return PhonePins(file.getString(KEY, null)) { file.edit().putString(KEY, it).apply() }
        }

        private fun write(pins: List<PhonePin>): String = JSONArray().apply {
            pins.forEach { pin ->
                put(
                    JSONObject().put("key", pin.key).put("space", pin.spaceId).put("place", pin.place.name)
                        .put("title", pin.title).put("url", pin.url).putOpt("icon", pin.icon),
                )
            }
        }.toString()

        private fun read(saved: String?): List<PhonePin> = runCatching {
            val rows = JSONArray(saved ?: return emptyList())
            List(rows.length()) { rows.getJSONObject(it) }.map { row ->
                PhonePin(
                    row.getString("key"), row.getString("space"), PinPlace.valueOf(row.getString("place")),
                    row.getString("title"), row.getString("url"), row.optString("icon").ifEmpty { null },
                )
            }
        }.getOrDefault(emptyList())
    }
}
