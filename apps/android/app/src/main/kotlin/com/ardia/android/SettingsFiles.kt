package com.ardia.android

import android.content.Context
import com.ardia.android.browse.AirTrafficStore
import com.ardia.android.browse.SitePermissions
import com.ardia.android.browse.TabNames
import com.ardia.android.reading.ReadingChoices
import com.ardia.android.spaces.PhonePins
import com.ardia.android.spaces.SpaceKeeper
import com.ardia.android.telemetry.PreferencesTelemetryStore
import com.ardia.browser.PageMediaSettingsStore

internal object SettingsFiles {
    private val readAtLaunch = listOf(
        ReadingChoices.FILE,
        AirTrafficStore.PREFERENCES,
        SitePermissions.PREFERENCES,
        SpaceKeeper.PREFERENCES,
        PhonePins.FILE,
        TabNames.FILE,
        PageMediaSettingsStore.FILE,
        PreferencesTelemetryStore.FILE,
    )

    fun load(context: Context) {
        val opened = readAtLaunch.map { name -> runCatching { context.getSharedPreferences(name, Context.MODE_PRIVATE) } }
        opened.forEach { file -> file.mapCatching { it.all } }
    }
}
