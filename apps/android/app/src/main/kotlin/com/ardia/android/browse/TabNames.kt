package com.ardia.android.browse

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.mutableStateMapOf
import com.ardia.mobile.Tab

object TabNames {
    const val LONGEST = 80
    const val FILE = "ardia.tabNames"
    private val names = mutableStateMapOf<String, String>()
    private val privates = HashSet<String>()
    private var file: SharedPreferences? = null

    fun open(context: Context, openTabs: Set<String>) {
        val saved = context.applicationContext.getSharedPreferences(FILE, Context.MODE_PRIVATE)
        file = saved
        val kept = saved.all.filterKeys { it in openTabs }.mapNotNull { (id, name) -> (name as? String)?.let { id to it } }
        names.putAll(kept)
        val gone = saved.all.keys - openTabs
        if (gone.isNotEmpty()) saved.edit().apply { gone.forEach(::remove) }.apply()
    }

    fun nameOf(tab: Tab): String? = names[tab.id]

    fun rename(tab: Tab, name: String) {
        val tidy = name.trim().take(LONGEST)
        val own = tidy.takeIf { it.isNotEmpty() && it != tab.title }
        if (own == null) names.remove(tab.id) else names[tab.id] = own
        if (tab.isPrivate) {
            privates.add(tab.id)
            return
        }
        file?.edit()?.apply { if (own == null) remove(tab.id) else putString(tab.id, own) }?.apply()
    }

    fun forgetPrivate() {
        privates.forEach(names::remove)
        privates.clear()
    }

    fun forgetAll() {
        names.clear()
        privates.clear()
        file?.edit()?.clear()?.apply()
    }
}
