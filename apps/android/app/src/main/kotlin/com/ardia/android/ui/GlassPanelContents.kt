package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.browse.selected
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.browser.PageState
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius

private val rowShape = Corners.of(Radius.card)

@Composable
internal fun GlassRowItem(
    state: GlassBarState,
    id: String,
    text: String,
    dark: Boolean,
    onPress: () -> Unit,
    chosen: Boolean = false,
    note: String? = null,
    danger: Boolean = false,
    trailing: (@Composable () -> Unit)? = null,
    leading: @Composable () -> Unit,
) {
    val run by rememberUpdatedState(onPress)
    DisposableEffect(id) { onDispose { state.rows.remove(id) } }
    val lit = chosen || state.hot == id
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 50.dp)
            .onGloballyPositioned { state.rows[id] = GlassRow(it.rootRect()) { run() } }
            .clip(rowShape)
            .background(if (lit) GlassInk.well(dark) else Color.Transparent)
            .clickable(role = Role.Button, onClick = onPress)
            .semantics { if (chosen) selected = true }
            .padding(start = 11.dp, end = if (trailing != null) 0.dp else 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(13.dp),
    ) {
        Box(Modifier.size(32.dp), contentAlignment = Alignment.Center) { leading() }
        Text(text, Modifier.weight(1f), style = MaterialType.bodyLarge, color = if (danger) GlassInk.danger(dark) else GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (note != null) Text(note, style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark), maxLines = 1)
        trailing?.invoke()
    }
}

@Composable
internal fun GlassHairline(dark: Boolean) {
    Box(Modifier.fillMaxWidth().padding(horizontal = 11.dp, vertical = 7.dp).height(1.dp).background(GlassInk.hairline(dark)))
}

@Composable
internal fun GlassHeader(text: String, dark: Boolean, note: String? = null, leading: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = 11.dp, end = 11.dp, top = 6.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        leading()
        Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialType.titleMedium, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (note != null) Text(note, style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark))
    }
}

@Composable
internal fun ProfilesPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val place = rememberBarPlace(browser)
    val still = LocalReduceMotion.current
    val at = place.profiles.indexOfFirst { it.id == place.profile.id }
    Column(Modifier.verticalScroll(rememberScrollState())) {
        place.profiles.forEachIndexed { index, profile ->
            GlassRowItem(
                state, "profile:${profile.id}", profile.name, dark,
                onPress = {
                    state.close()
                    if (index != at) state.showProfile(browser, place.space, profile.id, index > at, still)
                },
                chosen = index == at,
                trailing = if (profile.onPhone) ({
                    BarIconButton(ArdiaSymbols.ellipsis, "Edit ${profile.name}", { state.open(GlassPanel.EditProfile(profile, GlassPart.Spaces)) }, tint = GlassInk.quietInk(dark), size = Bar.fieldIcon, width = 40.dp)
                }) else null,
            ) { ProfileBadge(profile, 32.dp) }
        }
        if (browser.engine.separatesPrivatePages) {
            GlassHairline(dark)
            GlassRowItem(state, "profile:new", "New profile", dark, onPress = { state.open(GlassPanel.EditProfile(null, GlassPart.Spaces)) }) {
                Symbol(ArdiaSymbols.plus, tint = GlassInk.ink(dark))
            }
        }
    }
}

@Composable
internal fun SpacesPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val place = rememberBarPlace(browser)
    val snapshot by browser.snapshot.collectAsState()
    val still = LocalReduceMotion.current
    val incognito = place.space.id == Incognito.ID
    val at = place.line.indexOfFirst { it.id == place.space.id }
    Column(Modifier.verticalScroll(rememberScrollState())) {
        GlassHeader(GlassBarWords.SPACES, dark) { ProfileBadge(place.profile, 26.dp) }
        place.line.forEachIndexed { index, space ->
            val count = remember(snapshot, space) { if (incognito) snapshot.privates.size else browser.spaces.tabsIn(setOf(space.id)).size }
            GlassRowItem(
                state, "space:${space.id}", space.name, dark,
                onPress = {
                    state.close()
                    if (index != at) state.goTo(browser, space, index > at, still, profileChange = false)
                },
                chosen = index == at,
                note = GlassBarWords.tabCount(count),
                trailing = if (space.id != Incognito.ID && browser.spaces.lineup.value.isEditable(space)) ({
                    BarIconButton(ArdiaSymbols.ellipsis, "Edit ${space.name}", { state.open(GlassPanel.EditSpace(space, GlassPart.Spaces)) }, tint = GlassInk.quietInk(dark), size = Bar.fieldIcon, width = 40.dp)
                }) else null,
            ) { SpaceMark(space, dark, 32.dp) }
        }
        if (!incognito) {
            GlassHairline(dark)
            GlassRowItem(state, "space:new", "New space", dark, onPress = { state.open(GlassPanel.EditSpace(null, GlassPart.Spaces)) }) {
                Symbol(ArdiaSymbols.plus, tint = GlassInk.ink(dark))
            }
        }
    }
}

@Composable
internal fun GlassAction(icon: ImageVector, label: String, dark: Boolean, modifier: Modifier, enabled: Boolean = true, flipped: Boolean = false, dot: Boolean = false, onPress: () -> Unit) {
    val ink = GlassInk.ink(dark).let { if (enabled) it else it.copy(alpha = 0.38f) }
    Column(
        modifier
            .height(62.dp)
            .clip(rowShape)
            .background(GlassInk.well(dark))
            .clickable(enabled = enabled, role = Role.Button, onClick = onPress)
            .semantics(mergeDescendants = true) { if (dot) stateDescription = UPDATE_DOT_WORDS },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
    ) {
        Box {
            Symbol(icon, size = 22.dp, tint = ink, flipped = flipped)
            if (dot) NoticeDot(Modifier.align(Alignment.TopEnd), described = false)
        }
        Text(label, style = MaterialType.labelMedium, color = ink, maxLines = 1)
    }
}

@Composable
internal fun AddressPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val context = LocalContext.current
    val anchors = LocalSearchAnchors.current
    val snapshot by browser.snapshot.collectAsState()
    val tab = snapshot.selected() ?: return
    val page = browser.shownPage.collectAsState().value?.takeIf { it.id == tab.id }
    val live = page?.state?.collectAsState()?.value ?: PageState(url = tab.url, title = tab.title)
    val url = live.url ?: tab.url
    val title = live.title.ifBlank { tab.title }.ifBlank { shownHost(url) }
    var field by remember { mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
    Column {
        GlassHeader(title, dark) { Favicon(live.faviconUrl ?: tab.faviconUrl, url, 24.dp, isPrivate = tab.isPrivate) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            GlassAction(ArdiaSymbols.chevronLeft, "Back", dark, Modifier.weight(1f), enabled = live.canGoBack) { state.close(); page?.goBack() }
            GlassAction(ArdiaSymbols.chevronRight, "Forward", dark, Modifier.weight(1f), enabled = live.canGoForward) { state.close(); page?.goForward() }
            if (live.isLoading) {
                GlassAction(ArdiaSymbols.xmark, "Stop", dark, Modifier.weight(1f)) { state.close(); page?.stop() }
            } else {
                GlassAction(ArdiaSymbols.arrowClockwise, "Reload", dark, Modifier.weight(1f)) { state.close(); page?.reload() }
            }
            GlassAction(ArdiaSymbols.squareAndArrowUp, "Share", dark, Modifier.weight(1f)) { state.close(); runCatching { shareLink(context, url, title) } }
            GlassAction(ArdiaSymbols.ellipsis, "More", dark, Modifier.weight(1f)) { state.close(); browser.openPageMenu() }
        }
        Row(
            Modifier
                .padding(top = 10.dp)
                .fillMaxWidth()
                .height(52.dp)
                .onGloballyPositioned { field = it.rootRect() }
                .clip(Corners.pill)
                .background(GlassInk.well(dark))
                .clickable(role = Role.Button) {
                    anchors.note(SearchOrigin.Page, field)
                    state.close()
                    browser.editAddress()
                }
                .semantics { contentDescription = "Edit Address" }
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Symbol(ArdiaSymbols.magnifyingglass, size = Bar.fieldIcon, tint = GlassInk.quietInk(dark))
            Text(url.removePrefix("https://").removePrefix("www.").trimEnd('/'), style = MaterialType.bodyLarge, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

@Composable
internal fun CreatePanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val snapshot by browser.snapshot.collectAsState()
    val incognito by browser.incognito.collectAsState()
    val anchors = LocalSearchAnchors.current
    val still = LocalReduceMotion.current
    val separate = browser.engine.separatesPrivatePages
    val tab = snapshot.selected()?.takeIf { !it.isPrivate && !incognito }
    fun search(open: () -> Unit) {
        val plus = state.frames[GlassPart.Plus]
        if (plus != null) SearchOrigin.entries.forEach { anchors.note(it, plus) }
        state.close()
        open()
    }
    @Composable
    fun row(id: String, icon: ImageVector, text: String, onPress: () -> Unit) =
        GlassRowItem(state, "create:$id", text, dark, onPress) { Symbol(icon, size = 22.dp, tint = GlassInk.ink(dark)) }
    Column {
        if (separate) row("profile", SpaceIcons.person, "New profile") { state.open(GlassPanel.EditProfile(null, GlassPart.Plus)) }
        if (!incognito) row("space", ArdiaSymbols.squareOnSquareDashed, "New space") { state.open(GlassPanel.EditSpace(null, GlassPart.Plus)) }
        if (tab != null) row("folder", ArdiaSymbols.folderFill, "New folder") { state.open(GlassPanel.NewFolder(tab.id)) }
        if (snapshot.canReopen && !incognito) row("reopen", ArdiaSymbols.arrowUturnBackward, "Reopen closed tab") { state.close(); browser.reopenLastClosed() }
        if (separate) {
            row("incognito", ArdiaSymbols.eyes, "New incognito tab") {
                if (!incognito) state.goTo(browser, Incognito.space, down = true, still = still, profileChange = true)
                search(browser::newIncognitoTab)
            }
        }
        row("tab", ArdiaSymbols.plus, "New tab") {
            if (incognito) state.goTo(browser, browser.spaces.current, down = false, still = still, profileChange = true)
            search(browser::newRegularTab)
        }
    }
}

