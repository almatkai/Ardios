package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.LibrarySection
import com.ardia.android.theme.GlassInk
import com.ardia.browser.DownloadProgress
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.sidebarLeft

enum class SideTile(val label: String, val icon: ImageVector) {
    Incognito("Incognito", ArdiaSymbols.eyes),
    Bookmarks("Bookmarks", ArdiaSymbols.star),
    Library("Library", ArdiaSymbols.clockArrowCirclepath),
    Downloads("Downloads", ArdiaSymbols.arrowDownCircleFill),
    Settings("Settings", ArdiaSymbols.gearshape),
    ;

    companion object {
        const val COUNT = 4

        fun shown(separatesPrivatePages: Boolean): List<SideTile> = entries - if (separatesPrivatePages) Bookmarks else Incognito
    }
}

internal fun SideTile.press(browser: Browser, state: GlassBarState, still: Boolean) {
    if (this == SideTile.Incognito) {
        val incognito = browser.incognito.value
        return state.goTo(browser, if (incognito) browser.spaces.current else Incognito.space, down = !incognito, still = still, profileChange = true)
    }
    state.close()
    when (this) {
        SideTile.Bookmarks -> browser.openLibrary(LibrarySection.Bookmarks)
        SideTile.Library -> browser.openLibrary(LibrarySection.History)
        SideTile.Downloads -> browser.openLibrary(LibrarySection.Downloads)
        else -> browser.openSettings()
    }
}

@Composable
internal fun SideButton(icon: ImageVector, label: String, dark: Boolean, onPress: () -> Unit, modifier: Modifier = Modifier, lit: Boolean = false, dot: Boolean = false, flipped: Boolean = false, running: List<DownloadProgress>? = null) {
    Box(
        modifier
            .clip(Corners.of(SideDrawerSize.button))
            .background(GlassInk.well(dark).let { it.copy(alpha = it.alpha * if (lit) 2f else 0.7f) })
            .clickable(role = Role.Button, onClick = onPress)
            .semantics(mergeDescendants = true) {
                contentDescription = label
                if (lit) selected = true
                if (dot) stateDescription = UPDATE_DOT_WORDS
            },
        contentAlignment = Alignment.Center,
    ) {
        Symbol(icon, size = 20.dp, tint = GlassInk.ink(dark), flipped = flipped)
        if (running != null) DownloadRing(running, dark)
        if (dot) NoticeDot(Modifier.align(Alignment.TopEnd).offset(x = (-6).dp, y = 6.dp), described = false)
    }
}

@Composable
internal fun DockHead(browser: Browser, state: GlassBarState, dark: Boolean, onRight: Boolean, onCollapse: () -> Unit) {
    val still = LocalReduceMotion.current
    val incognito by browser.incognito.collectAsState()
    val dot = rememberUpdateDot()
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = SideDrawerSize.edge).padding(top = 8.dp, bottom = 4.dp)) {
        val gap = 6.dp
        val button = Modifier.size(minOf(44.dp, (maxWidth - gap * SideTile.COUNT) / (SideTile.COUNT + 1)), 40.dp)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
            SideButton(ArdiaSymbols.sidebarLeft, "Shrink Sidebar", dark, onCollapse, button, flipped = onRight)
            Row(Modifier.weight(1f), horizontalArrangement = Arrangement.spacedBy(gap, AbsoluteAlignment.Right)) {
                SideTile.shown(browser.engine.separatesPrivatePages).forEach { tile ->
                    SideButton(tile.icon, tile.label, dark, { tile.press(browser, state, still) }, button, lit = tile == SideTile.Incognito && incognito, dot = tile == SideTile.Settings && dot)
                }
            }
        }
    }
}

@Composable
private fun DownloadRing(running: List<DownloadProgress>, dark: Boolean) {
    val known = running.filter { it.fraction != null }
    val share = if (known.size == running.size) known.sumOf { it.bytes }.toFloat() / known.sumOf { it.total ?: 0L }.coerceAtLeast(1L) else null
    val size = Modifier.size(36.dp)
    val ink = GlassInk.ink(dark)
    if (share == null) {
        CircularProgressIndicator(size, color = ink, strokeWidth = 2.5.dp, trackColor = GlassInk.well(dark))
    } else {
        CircularProgressIndicator({ share.coerceIn(0f, 1f) }, size, color = ink, strokeWidth = 2.5.dp, trackColor = GlassInk.well(dark))
    }
}
