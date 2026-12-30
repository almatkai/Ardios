package com.ardia.android.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.DragScope
import androidx.compose.foundation.gestures.DraggableState
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerDefaults
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.browse.TabGroupLayout
import com.ardia.android.browse.TabNames
import com.ardia.android.browse.parseTone
import com.ardia.android.browse.setTabGroupCollapsed
import com.ardia.android.media.isSplit
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.spaces.PhonePin
import com.ardia.android.spaces.PhonePins
import com.ardia.android.sync.AndroidSync
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.bookmark
import com.ardia.mobile.PinPlace
import com.ardia.mobile.SyncView
import com.ardia.mobile.Tab
import com.ardia.mobile.TabAction
import com.ardia.mobile.TabGroup
import com.ardia.mobile.TabPatch
import com.ardia.mobile.TabSpaces
import com.ardia.mobile.ViewPinnedSection
import com.ardia.mobile.ViewPinnedTab
import com.ardia.mobile.ViewProfile
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch

data class SideLink(val key: String, val title: String, val url: String, val icon: String?)

data class SidePin(val key: String, val title: String, val icon: String?, val color: String?, val link: SideLink?, val folder: List<SideLink>) {
    val links: List<SideLink> get() = link?.let(::listOf) ?: folder
}

data class SidePins(val spaceId: String?, val favorites: List<SidePin>, val pinned: List<SidePin>, val favoritesSpace: String? = spaceId) {
    val keys: Set<String> get() = (favorites + pinned).flatMap { it.links }.map { it.key }.toSet()

    fun plus(phone: List<PhonePin>): SidePins {
        fun at(place: PinPlace) = phone.filter { it.place == place }.map { pin ->
            val link = SideLink(pin.key, remoteTitle(pin.title, pin.url), pin.url, pin.icon)
            SidePin(link.key, link.title, link.icon, null, link, emptyList())
        }
        fun beside(own: List<SidePin>, place: PinPlace): List<SidePin> {
            val urls = own.flatMapTo(HashSet()) { pin -> pin.links.map { it.url } }
            return own + at(place).filter { pin -> pin.links.all { urls.add(it.url) } }
        }
        return if (phone.isEmpty()) this else copy(favorites = beside(favorites, PinPlace.FAVORITES), pinned = beside(pinned, PinPlace.PINNED))
    }

    companion object {
        val none = SidePins(null, emptyList(), emptyList())

        fun of(view: SyncView?, spaces: TabSpaces?, incognito: Boolean, owner: String? = null): SidePins {
            if (incognito) return none
            val current = spaces?.current
            val space = shownProfile(view, spaces)?.takeIf { current == null || it.syncId == current } ?: return ofOwner(view, owner)
            return SidePins(
                spaceId = space.syncId,
                favorites = favoritesOf(space),
                pinned = space.pinned.sections.mapNotNull(::pinOf),
            )
        }

        private fun ofOwner(view: SyncView?, owner: String?): SidePins {
            val space = view?.profiles?.firstOrNull { owner != null && it.loginsOwner == owner } ?: return none
            return SidePins(null, favoritesOf(space), emptyList(), space.syncId)
        }

        private fun favoritesOf(space: ViewProfile): List<SidePin> = space.pinned.tiles.map { tile ->
            val link = linkOf(tile.tab)
            val folder = tile.folder.orEmpty().map(::linkOf)
            SidePin(link.key, link.title, link.icon, null, link.takeIf { folder.isEmpty() }, folder)
        }

        private fun linkOf(tab: ViewPinnedTab) = SideLink(tab.key, remoteTitle(tab.title, tab.url), tab.url, tab.icon)

        private fun pinOf(section: ViewPinnedSection): SidePin? = when (section) {
            is ViewPinnedSection.Tab -> linkOf(section.v1).let { SidePin(it.key, it.title, it.icon, null, it, emptyList()) }
            is ViewPinnedSection.Group -> linksIn(section).takeIf { it.isNotEmpty() }?.let { SidePin(section.v1.key, section.v1.name, section.v1.icon, section.v1.color, null, it) }
        }

        private fun linksIn(section: ViewPinnedSection): List<SideLink> = when (section) {
            is ViewPinnedSection.Tab -> listOf(linkOf(section.v1))
            is ViewPinnedSection.Group -> section.v1.items.flatMap(::linksIn)
        }
    }
}

sealed interface SideCell {
    data class Open(val tab: Tab, val inFolder: Boolean) : SideCell
    data class Folder(val group: TabGroup, val count: Int) : SideCell
}

fun sideCells(tabs: List<Tab>, groups: List<TabGroup>, pins: Set<String>): List<SideCell> {
    val loose = tabs.filter { it.pinnedKey == null || it.pinnedKey !in pins }
    val slots = TabGroupLayout.arranged(loose, groups)
    val seen = HashSet<String>()
    return slots.flatMap { slot ->
        val group = slot.group ?: return@flatMap listOf(SideCell.Open(slot.tab, false))
        val head = if (seen.add(group.id)) listOf(SideCell.Folder(group, slots.count { it.group?.id == group.id })) else emptyList()
        if (group.collapsed) head else head + SideCell.Open(slot.tab, true)
    }
}

private val LocalRowRoom = staticCompositionLocalOf { true }

internal object SideSize {
    val closeRoom = 164.dp
    val menuRoom = 156.dp
    val head = 52.dp
    val row = 48.dp
    val tile = 42.dp
    val tileIcon = 22.dp
    val shelfIcon = 28.dp
    val mini = 14.dp
    val tiny = 10.dp
    val folderGap = 4.dp
    val folderCorner = 11.dp
    val strip = 48.dp
    val cell = 38.dp
    val name = 104.dp
    val gap = 8.dp
    val icon = 24.dp
    val corner = 14.dp
    val edge = 12.dp
    val top = 4.dp
    val short = 560.dp
    val tileRoom = 66.dp
    val profileRoom = 80.dp
    const val TILES = 3
    const val MOST_TILES = 5
    const val TILES_SHARE = 0.27f
    const val PINS_SHARE = 0.24f
    const val PINS_MOST = 0.5f
    const val FADED = 0.35f
    const val ASIDE = 0.6f
    const val TURNS = 0.15f
}

private val sideText = MaterialType.bodyLarge.copy(fontSize = 15.sp, letterSpacing = 0.sp)

@Composable
internal fun TabsPanel(browser: Browser, state: GlassBarState, dark: Boolean, onRight: Boolean, head: (@Composable () -> Unit)?) {
    val place = rememberBarPlace(browser)
    val still = LocalReduceMotion.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val anchors = LocalSearchAnchors.current
    val snapshot by browser.snapshot.collectAsState()
    val beside = head == null
    val drag = if (beside) state.sideDrag else remember { SideDrag() }
    val rising = SidebarLayout.of(browser.store.settingValues.collectAsState().value) == SidebarLayout.Bottom
    val origin = remember { mutableStateOf(Offset.Zero) }
    val here = place.space
    val line = place.line
    val at = line.indexOfFirst { it.id == here.id }.coerceAtLeast(0)
    val pager = rememberPagerState(at) { line.size }
    var jumping by remember { mutableStateOf(false) }
    val fling = PagerDefaults.flingBehavior(pager, snapPositionalThreshold = SideSize.TURNS)
    val lineNow by rememberUpdatedState(line)
    val hereNow by rememberUpdatedState(here)
    fun go(space: BarSpace) {
        val from = lineNow.indexOfFirst { it.id == hereNow.id }
        state.goTo(browser, space, lineNow.indexOf(space) > from, still, profileChange = space.profileId != hereNow.profileId)
    }
    fun turn(to: Int) {
        if (to < 0) return
        scope.launch {
            jumping = true
            try {
                if (still) pager.scrollToPage(to) else pager.animateScrollToPage(to)
            } finally {
                jumping = false
            }
        }
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.drop(1).collect { page ->
            lineNow.getOrNull(page)?.takeIf { it.place != hereNow.place }?.let(::go)
        }
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.currentPage }.drop(1).collect { if (pager.isScrollInProgress && !jumping) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick) }
    }
    LaunchedEffect(at, line) { if (pager.settledPage != at && !pager.isScrollInProgress) pager.scrollToPage(at) }
    DisposableEffect(state, pager) {
        state.pageTone = {
            val position = (pager.currentPage + pager.currentPageOffsetFraction).coerceIn(0f, (lineNow.size - 1).coerceAtLeast(0).toFloat())
            val low = position.toInt()
            val from = lineNow.getOrNull(low) ?: hereNow
            lerp(toneOf(from), toneOf(lineNow.getOrNull(low + 1) ?: from), position - low)
        }
        onDispose { state.pageTone = null }
    }
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .onGloballyPositioned { origin.value = it.positionInRoot() }
            .windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout).only(WindowInsetsSides.Vertical + if (onRight) WindowInsetsSides.Right else WindowInsetsSides.Left)),
    ) {
        val tall = maxHeight - if (head != null) SideSize.head else 0.dp
        CompositionLocalProvider(LocalRowRoom provides (maxWidth >= SideSize.closeRoom)) { Column(Modifier.fillMaxSize()) {
            head?.invoke()
            HorizontalPager(pager, Modifier.weight(1f).fillMaxWidth().systemGestureExclusion(), beyondViewportPageCount = 1, flingBehavior = fling, key = { line.getOrNull(it)?.place ?: it }, userScrollEnabled = !drag.moving) { page ->
                line.getOrNull(page)?.let { SpacePage(browser, state, place, it, it.id == here.id, dark, drag, tall, rising, line.takeIf { beside }) { to -> turn(line.indexOf(to)) } }
            }
            if (beside) {
                NewTabCard(browser, state, dark, snapshot.canReopen && here.id != Incognito.ID, Modifier.padding(horizontal = SideSize.edge).padding(top = SideSize.edge, bottom = SideSize.edge)) { frame ->
                    startTab(browser, state, anchors, frame)
                }
                return@Column
            }
            NewTabRow(browser, state, dark, snapshot.canReopen && here.id != Incognito.ID, GlassBarWords.NEW_TAB, Modifier.padding(horizontal = SideSize.edge).padding(top = SideSize.gap)) { frame ->
                startTab(browser, state, anchors, frame)
            }
            SpaceStrip(line, pager, dark, onNew = { state.open(GlassPanel.Create) }, onGo = ::turn)
        }
    } }
    if (!beside) DragFace(drag, origin.value, dark)
}

internal fun startTab(browser: Browser, state: GlassBarState, anchors: SearchAnchors, frame: Rect?) {
    val from = if (state.docked != null) state.frames[GlassPart.Plus] else frame
    if (from != null) SearchOrigin.entries.forEach { anchors.note(it, from) }
    state.close()
    browser.newTab()
}

internal class SpaceLine(
    val pins: SidePins,
    val opened: Map<String, Tab>,
    val cells: List<SideCell>,
    val selectedId: String?,
    val actions: LinkActions,
    val land: (SideLoad, SideZone) -> Unit,
) {
    fun isLit(pin: SidePin): Boolean = pin.links.any { opened[it.key]?.id.let { id -> id != null && id == selectedId } }
}

@Composable
internal fun rememberSpaceLine(browser: Browser, space: BarSpace, here: Boolean, onOpen: () -> Unit): SpaceLine {
    val snapshot by browser.snapshot.collectAsState()
    val groups by browser.store.groups.collectAsState()
    val incognito = space.id == Incognito.ID
    val android = rememberAndroidSync()
    val view = syncedView(syncStateOf(android))
    val phonePins by browser.phonePins.all.collectAsState()
    val lineup by browser.spaces.lineup.collectAsState()
    val pins = remember(view, phonePins, snapshot.spaces, space, incognito, lineup) {
        val own = if (incognito) emptyList() else phonePins.filter { it.spaceId == space.id || it.place == PinPlace.FAVORITES && lineup.space(it.spaceId)?.profileId == space.profileId }
        SidePins.of(view, snapshot.spaces.copy(current = space.id), incognito, space.profileId).plus(own)
    }
    val opened = remember(snapshot.open) { snapshot.open.mapNotNull { tab -> tab.pinnedKey?.let { it to tab } }.toMap() }
    val tabs = remember(snapshot, groups, space) { browser.lineOf(space) }
    val cells = remember(tabs, groups, pins) { sideCells(tabs, groups, pins.keys) }
    val selectedId = if (here) snapshot.selectedId else tabs.maxByOrNull { it.lastActiveMs }?.id
    val actions = linkActions(browser, pins.spaceId ?: space.id.takeIf { snapshot.spaces.isSplit() }, onOpen)
    return SpaceLine(pins, opened, cells, selectedId, actions) { load, zone -> browser.landPin(android, pins, space, load, zone) }
}

internal fun leaveSide(browser: Browser, state: GlassBarState) {
    state.close()
    if (state.docked != null && browser.search.value != null) browser.cancelSearch()
}

@Composable
private fun SpacePage(browser: Browser, state: GlassBarState, place: BarPlaceNow, space: BarSpace, here: Boolean, dark: Boolean, drag: SideDrag, tall: Dp, rising: Boolean, spaces: List<BarSpace>?, onGo: (BarSpace) -> Unit) {
    val still = LocalReduceMotion.current
    val incognito = space.id == Incognito.ID
    val line = rememberSpaceLine(browser, space, here) { leaveSide(browser, state) }
    val pins = line.pins
    val opened = line.opened
    val cells = line.cells
    val selectedId = line.selectedId
    val actions = line.actions
    val land = line.land
    val short = tall < SideSize.short
    val row: @Composable (SideCell) -> Unit = { cell ->
        when (cell) {
            is SideCell.Open -> OpenRow(cell, dark, cell.tab.id == selectedId, incognito, drag, land, close = { browser.closeTab(cell.tab.id) }, swipedAway = { browser.closeTabUndoably(cell.tab.id) }, bookmark = { browser.addBookmark(cell.tab) }) {
                leaveSide(browser, state)
                browser.showTab(cell.tab.id)
            }
            is SideCell.Folder -> SideRow(
                cell.group.name, dark,
                Modifier.clickable(role = Role.Button) { browser.setTabGroupCollapsed(cell.group.id, !cell.group.collapsed) }
                    .semantics { stateDescription = if (cell.group.collapsed) "Collapsed" else "Expanded" },
                note = "${cell.count}",
            ) { Symbol(if (cell.group.collapsed) ArdiaSymbols.folderFill else ArdiaSymbols.chevronDown, size = 20.dp, tint = GlassInk.ink(dark)) }
        }
    }
    val pinned: @Composable (SidePin) -> Unit = { pin ->
        val tab = pin.link?.let { opened[it.key] }
        val close: (() -> Unit)? = tab?.let { { browser.closeTab(it.id) } }
        val lit = line.isLit(pin)
        val load = SideLoad.Pin(pin, SideZone.Pinned)
        val held = pin.link != null
        SideSwipe(
            left = SwipeAct(PinWords.UNPIN, ArdiaSymbols.pinFill, danger = true) { land(load, SideZone.Open) }.takeIf { held },
            right = SwipeAct(PinWords.FAVORITE, ArdiaSymbols.star) { land(load, SideZone.Favorites) }.takeIf { held },
            dark = dark,
        ) {
            PinPress(pin, SideZone.Pinned, actions, drag, land, close) { press ->
                SideRow(
                    pin.title, dark, press,
                    lit = lit,
                    faded = drag.holds("pin:${pin.key}"),
                    close = close.takeIf { lit },
                ) { PinIcon(pin, SideSize.icon, dark, tab?.faviconUrl) }
            }
        }
    }
    val list = rememberLazyListState(SideList.firstShown(cells.indexOfFirst { it is SideCell.Open && it.tab.id == selectedId }, cells.size, rising))
    val favorites: @Composable () -> Unit = {
        if (spaces == null) DropZone(drag, SideZone.Favorites, dark, empty = pins.favorites.isEmpty(), if (rising) Modifier else Modifier.padding(top = SideSize.top)) {
            if (pins.favorites.isNotEmpty()) {
                Column(if (short) Modifier else Modifier.heightIn(max = tall * SideSize.TILES_SHARE).verticalScroll(rememberScrollState())) {
                    FavoriteTiles(pins.favorites, opened, selectedId, dark, actions, drag, land, browser::closeTab)
                }
            }
        }
    }
    val title: @Composable () -> Unit = {
        val edge = Modifier.onGloballyPositioned { if (here) drag.edges = drag.edges.copy(pinned = it.positionInRoot().y, rising = rising) }
        val onProfile: (BarProfile) -> Unit = { profile ->
            state.showProfile(browser, space, profile.id, down = true, still = still)
        }
        if (spaces == null) {
            SpaceTitle(browser, state, place, space, dark, edge, onProfile)
        } else {
            SpaceCard(browser, state, place, space, spaces, SpaceCardWords.holds(cells.count { it is SideCell.Open }, pins.pinned.size), dark, edge, onProfile, onGo)
        }
    }
    val pinnedTabs: @Composable () -> Unit = {
        DropZone(drag, SideZone.Pinned, dark, empty = pins.pinned.isEmpty(), Modifier) {
            Column(if (short) Modifier else Modifier.heightIn(max = maxOf(tall * SideSize.PINS_SHARE, tall * SideSize.PINS_MOST - SideSize.row * cells.size)).verticalScroll(rememberScrollState())) {
                pins.pinned.forEach { pin -> key(pin.key) { pinned(pin) } }
            }
        }
    }
    val openEdge = Modifier.fillMaxWidth().onGloballyPositioned { if (here) drag.edges = drag.edges.copy(open = it.positionInRoot().y) }
    val openTabs: @Composable ColumnScope.(Modifier) -> Unit = { modifier ->
        if (short) {
            Column(modifier.fillMaxWidth().heightIn(min = SideSize.row)) { cells.forEach { cell -> key(keyOf(cell)) { row(cell) } } }
        } else {
            LazyColumn(modifier.fillMaxWidth().weight(1f), list, verticalArrangement = if (rising) Arrangement.Bottom else Arrangement.Top) { items(cells, key = ::keyOf) { row(it) } }
        }
    }
    Column(Modifier.fillMaxSize().padding(horizontal = SideSize.edge).then(if (short) Modifier.verticalScroll(rememberScrollState(if (rising) Int.MAX_VALUE else 0)) else Modifier)) {
        if (rising) {
            openTabs(Modifier)
            Box(openEdge) { if (pins.pinned.isNotEmpty()) SideDivider(dark, Modifier) }
            pinnedTabs()
            title()
            favorites()
        } else {
            favorites()
            title()
            pinnedTabs()
            if (pins.pinned.isNotEmpty()) SideDivider(dark, Modifier)
            openTabs(openEdge)
        }
    }
}

object SideList {
    private const val NEAR = 6

    fun firstShown(selected: Int, count: Int, rising: Boolean): Int = when {
        rising && (selected < 0 || count - selected <= NEAR) -> (count - 1).coerceAtLeast(0)
        else -> (selected - 1).coerceAtLeast(0)
    }
}

internal fun keyOf(cell: SideCell): String = when (cell) {
    is SideCell.Open -> "tab:${cell.tab.id}"
    is SideCell.Folder -> "folder:${cell.group.id}"
}

@Composable
private fun NewTabRow(browser: Browser, state: GlassBarState, dark: Boolean, reopens: Boolean, label: String, modifier: Modifier, onNew: (Rect?) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val frame = remember { mutableStateOf<Rect?>(null) }
    BoxWithConstraints(modifier) {
        val roomy = maxWidth >= SideSize.menuRoom
        Row(
            Modifier
                .fillMaxWidth()
                .height(SideSize.row)
                .onGloballyPositioned { frame.value = it.rootRect() }
                .clip(Corners.of(SideSize.corner))
                .background(GlassInk.well(dark).let { it.copy(alpha = it.alpha * 0.6f) })
                .combinedClickable(role = Role.Button, onLongClickLabel = "More", onLongClick = { menu = true }) { onNew(frame.value) }
                .padding(start = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(Modifier.size(26.dp), contentAlignment = Alignment.Center) { Symbol(ArdiaSymbols.plus, size = 20.dp, tint = GlassInk.ink(dark)) }
            Text(label, Modifier.weight(1f), style = sideText, color = GlassInk.quietInk(dark), maxLines = 1, softWrap = false)
            Box {
                if (roomy) BarIconButton(ArdiaSymbols.chevronDown, "More", { menu = true }, tint = GlassInk.ink(dark), size = 16.dp, width = 40.dp)
                NewTabMenu(browser, state, menu, reopens) { menu = false }
            }
        }
    }
}

@Composable
internal fun NewTabMenu(browser: Browser, state: GlassBarState, expanded: Boolean, reopens: Boolean, onDismiss: () -> Unit) {
    ExpressiveMenu(expanded = expanded, onDismissRequest = onDismiss) {
        fun go(then: () -> Unit) {
            onDismiss()
            state.close()
            then()
        }
        menuItem(text = { Text("Tab Cards") }, leadingIcon = { Symbol(ArdiaSymbols.squareStack) }, onClick = { go(browser::showDeck) })
        if (reopens) menuItem(text = { Text("Reopen Closed Tab") }, leadingIcon = { Symbol(ArdiaSymbols.arrowUturnBackward) }, onClick = { go { browser.reopenLastClosed() } })
    }
}

@Composable
internal fun SideDivider(dark: Boolean, modifier: Modifier) {
    val ink = GlassInk.hairline(dark)
    Box(
        modifier.fillMaxWidth().height(SideSize.gap * 2).padding(horizontal = SideSize.gap).drawBehind {
            val dash = 4.dp.toPx()
            drawLine(ink, Offset(0f, size.height / 2), Offset(size.width, size.height / 2), 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, dash)))
        },
    )
}

object StripTurn {
    private const val FLICK_DP = 250f

    fun landing(moved: Float, velocityDp: Float, began: Int, count: Int): Int {
        val flicked = abs(velocityDp) > FLICK_DP
        val step = when {
            flicked && velocityDp * moved > 0f -> if (moved > 0f) 1 else -1
            flicked || abs(moved) < SideSize.TURNS -> 0
            else -> if (moved > 0f) 1 else -1
        }
        return (began + step).coerceIn(0, (count - 1).coerceAtLeast(0))
    }
}

private class PagerDrag(private val pager: PagerState) : DraggableState {
    override suspend fun drag(dragPriority: MutatePriority, block: suspend DragScope.() -> Unit) = pager.scroll(dragPriority) {
        val scroll = this
        block(object : DragScope {
            override fun dragBy(pixels: Float) {
                scroll.scrollBy(-pixels)
            }
        })
    }

    override fun dispatchRawDelta(delta: Float) {
        pager.dispatchRawDelta(-delta)
    }
}

@Composable
private fun SpaceStrip(line: List<BarSpace>, pager: PagerState, dark: Boolean, onNew: () -> Unit, onGo: (Int) -> Unit) {
    val drag = remember(pager) { PagerDrag(pager) }
    val still = LocalReduceMotion.current
    val density = LocalDensity.current.density
    var began by remember { mutableIntStateOf(0) }
    Row(Modifier.fillMaxWidth().height(SideSize.strip).padding(start = SideSize.edge), verticalAlignment = Alignment.CenterVertically) {
        BoxWithConstraints(
            Modifier.weight(1f).fillMaxHeight()
                .draggable(
                    drag, Orientation.Horizontal,
                    onDragStarted = { began = pager.currentPage },
                    onDragStopped = { velocity ->
                        val to = StripTurn.landing(pager.currentPage + pager.currentPageOffsetFraction - began, -velocity / density, began, line.size)
                        if (still) pager.scrollToPage(to) else pager.animateScrollToPage(to)
                    },
                ),
            contentAlignment = Alignment.Center,
        ) {
            val cell = minOf(SideSize.cell, maxWidth / line.size.coerceAtLeast(1))
            if (line.size > 1) Row(Modifier.fillMaxHeight()) {
                line.forEachIndexed { index, space ->
                    val now = index == pager.currentPage
                    Box(
                        Modifier.width(cell).fillMaxHeight()
                            .clickable(interactionSource = null, indication = null, role = Role.Tab) { onGo(index) }
                            .semantics {
                                selected = now
                                contentDescription = space.name
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        val shown by animateFloatAsState(if (now) 1f else SideSize.ASIDE, tween(160), label = "space")
                        Box(Modifier.clearAndSetSemantics {}.graphicsLayer { alpha = shown }) {
                            if (now || cell >= SideSize.icon) SpaceMark(space, dark, SideSize.icon) else Box(Modifier.size(6.dp).background(GlassInk.ink(dark), Corners.pill))
                        }
                    }
                }
            }
        }
        BarIconButton(ArdiaSymbols.plus, GlassBarWords.CREATE, onNew, tint = GlassInk.ink(dark), size = 20.dp, width = 40.dp)
    }
}

@Composable
private fun SpaceTitle(browser: Browser, state: GlassBarState, place: BarPlaceNow, space: BarSpace, dark: Boolean, modifier: Modifier, onProfile: (BarProfile) -> Unit) {
    val profile = place.profiles.firstOrNull { it.id == space.profileId } ?: place.profile
    Row(
        modifier.padding(vertical = SideSize.gap).fillMaxWidth().height(SideSize.row).clip(Corners.of(SideSize.corner))
            .background(GlassInk.well(dark).let { it.copy(alpha = it.alpha * 0.5f) }).padding(start = 10.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.clearAndSetSemantics {}) { SpaceMark(space, dark, 26.dp) }
        Text(
            space.name, Modifier.padding(start = 8.dp, end = 4.dp).widthIn(max = SideSize.name).semantics { heading() },
            style = sideText, fontWeight = FontWeight.SemiBold, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        if (space.id != Incognito.ID) BoxWithConstraints(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) {
            val roomy = maxWidth >= SideSize.profileRoom
            ProfileSwitch(browser, state, place, profile, dark, named = { count -> count > 1 && roomy }, onProfile)
        }
    }
}

@Composable
internal fun ProfileSwitch(browser: Browser, state: GlassBarState, place: BarPlaceNow, profile: BarProfile, dark: Boolean, named: (Int) -> Boolean, onProfile: (BarProfile) -> Unit) {
    val profiles = place.profiles.filter { it.id != Incognito.ID }
    var menu by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier.height(40.dp).clip(Corners.of(SideSize.corner))
                .clickable(role = Role.Button) { menu = true }
                .semantics(mergeDescendants = true) { contentDescription = "Profile, ${profile.name}" }
                .padding(horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            ProfileBadge(profile, 20.dp)
            if (named(profiles.size)) Text(profile.name, style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        ExpressiveMenu(expanded = menu, onDismissRequest = { menu = false }) {
            profiles.forEach { one ->
                menuItem(text = { Text(one.name, maxLines = 1, overflow = TextOverflow.Ellipsis) }, leadingIcon = { ProfileBadge(one, 22.dp) }, selected = if (one.id == profile.id) true else null, onClick = {
                    menu = false
                    if (one.id != profile.id) onProfile(one)
                })
            }
            if (browser.engine.separatesPrivatePages) {
                nextGroup()
                menuItem(text = { Text("New Profile") }, leadingIcon = { Symbol(ArdiaSymbols.plus) }, onClick = {
                    menu = false
                    state.open(GlassPanel.EditProfile(null, GlassPart.Spaces))
                })
            }
        }
    }
}

private fun Browser.landPin(sync: AndroidSync?, pins: SidePins, space: BarSpace, load: SideLoad, zone: SideZone) {
    val place = zone.place
    val link = (load as? SideLoad.Pin)?.pin?.link
    if (load is SideLoad.Pin && link == null) return
    val target = if (place == PinPlace.FAVORITES) pins.favoritesSpace else pins.spaceId
    val origin = pins.spaceId ?: pins.favoritesSpace
    if (link != null && (sync == null || origin == null || PhonePins.isPhonePin(link.key))) {
        if (place != null) {
            phonePins.move(link.key, place)
        } else {
            keepUnpinned(link, pins, space)
            phonePins.unpin(link.key)
        }
        return
    }
    if (place != null && (sync == null || target == null)) {
        if (load is SideLoad.Open) tieToPin(load.tab.id, phonePins.pin(space.id, place, tabTitle(load.tab), load.tab.url, load.tab.faviconUrl))
        if (link == null) return
        phonePins.pin(space.id, place, link.title, link.url, link.icon)
    }
    if (sync == null || link != null && origin == null) return
    changePins {
        when {
            load is SideLoad.Open -> {
                val key = if (place != null && target != null) sync.pinTab(load.tab.url, TabNames.nameOf(load.tab) ?: load.tab.title, place, target) else null
                if (key != null) tieToPin(load.tab.id, key)
                key != null
            }
            link == null || origin == null -> false
            place == null || target == null -> (sync.unpin(link.key, origin) != null).also { if (it) keepUnpinned(link, pins, space) }
            else -> sync.movePin(link.key, place, target) != null
        }
    }
}

private fun Browser.keepUnpinned(link: SideLink, pins: SidePins, space: BarSpace) {
    val spaceId = pins.spaceId ?: space.id.takeIf { snapshot.value.spaces.isSplit() }
    val page = unpinnedPage(link, lineOf(space), pins.keys, spaceId, snapshot.value.selectedId) ?: return
    val opened = store.apply(TabAction.Open(page))?.opened ?: return
    if (link.icon != null) store.apply(TabAction.Update(opened.id, TabPatch(url = null, title = null, faviconUrl = link.icon, themeColor = null, snapshotFile = null, pinnedKey = null)))
}

object PinWords {
    const val TO_FAVORITES = "Add to Favorites"
    const val TO_PINNED = "Pin Tab"
    const val MOVE_TO_FAVORITES = "Move to Favorites"
    const val MOVE_TO_PINNED = "Move to Pinned"
    const val UNPIN = "Unpin"
    const val PIN = "Pin"
    const val FAVORITE = "Favorite"
    const val CLOSE = "Close"
    const val BOOKMARK = "Add to Bookmarks"
    const val OPEN_ALL = "Open All"
}

private fun MenuItems.pinItems(load: SideLoad, land: (SideLoad, SideZone) -> Unit, onDone: () -> Unit) {
    val isOpen = load.from == SideZone.Open
    if (load.from != SideZone.Pinned) {
        menuItem(text = { Text(if (isOpen) PinWords.TO_PINNED else PinWords.MOVE_TO_PINNED) }, leadingIcon = { Symbol(ArdiaSymbols.pinFill) }, onClick = { onDone(); land(load, SideZone.Pinned) })
    }
    if (load.from != SideZone.Favorites) {
        menuItem(text = { Text(if (isOpen) PinWords.TO_FAVORITES else PinWords.MOVE_TO_FAVORITES) }, leadingIcon = { Symbol(ArdiaSymbols.star) }, onClick = { onDone(); land(load, SideZone.Favorites) })
    }
    if (!isOpen) menuItem(text = { Text(PinWords.UNPIN) }, leadingIcon = { Symbol(ArdiaSymbols.xmark) }, onClick = { onDone(); land(load, SideZone.Open) })
}

@Composable
private fun OpenRow(cell: SideCell.Open, dark: Boolean, lit: Boolean, incognito: Boolean, drag: SideDrag, land: (SideLoad, SideZone) -> Unit, close: () -> Unit, swipedAway: () -> Unit, bookmark: () -> Unit, show: () -> Unit) {
    val tab = cell.tab
    val load = SideLoad.Open(tab)
    SideSwipe(
        left = SwipeAct(PinWords.CLOSE, ArdiaSymbols.xmark, danger = true, run = swipedAway),
        right = SwipeAct(PinWords.PIN, ArdiaSymbols.pinFill) { land(load, SideZone.Pinned) }.takeIf { !incognito && isWebUrl(tab.url) },
        dark = dark,
    ) { OpenPress(tab, incognito, drag, land, close, bookmark, show) { press ->
        SideRow(
            tabTitle(tab), dark, press,
            lit = lit,
            quick = tab.isQuick,
            indent = if (cell.inFolder) 20.dp else 0.dp,
            faded = drag.holds(load.id),
            close = close.takeIf { lit },
        ) { Favicon(tab.faviconUrl, tab.url, SideSize.icon, isPrivate = tab.isPrivate) }
    } }
}

@Composable
internal fun OpenPress(tab: Tab, incognito: Boolean, drag: SideDrag, land: (SideLoad, SideZone) -> Unit, close: () -> Unit, bookmark: () -> Unit, show: () -> Unit, face: @Composable (Modifier) -> Unit) {
    val load = SideLoad.Open(tab)
    var menu by remember(tab.id) { mutableStateOf(false) }
    var naming by remember(tab.id) { mutableStateOf(false) }
    val holds = !incognito && isWebUrl(tab.url)
    Box {
        face(
            if (holds) Modifier.clickable(role = Role.Button, onClick = show).sideHold(drag, load, { menu = true }, land) else Modifier.combinedClickable(role = Role.Button, onLongClickLabel = "More", onLongClick = { menu = true }, onClick = show),
        )
        ExpressiveMenu(expanded = menu, onDismissRequest = { menu = false }) {
            if (holds) pinItems(load, land) { menu = false }
            if (holds) bookmarkItem(bookmark) { menu = false }
            menuItem(text = { Text(TabNameWords.RENAME) }, leadingIcon = { Symbol(ArdiaSymbols.characterCursorIbeam) }, onClick = {
                menu = false
                naming = true
            })
            closeItem(close) { menu = false }
        }
        if (naming) TabNameDialog(tab) { naming = false }
    }
}

private fun MenuItems.bookmarkItem(bookmark: () -> Unit, onDone: () -> Unit) =
    menuItem(text = { Text(PinWords.BOOKMARK) }, leadingIcon = { Symbol(ArdiaSymbols.bookmark) }, onClick = { onDone(); bookmark() })

private fun MenuItems.closeItem(close: () -> Unit, onDone: () -> Unit) =
    menuItem(text = { Text("Close Tab") }, leadingIcon = { Symbol(ArdiaSymbols.xmark) }, onClick = { onDone(); close() })

@Composable
private fun DropZone(drag: SideDrag, zone: SideZone, dark: Boolean, empty: Boolean, modifier: Modifier, content: @Composable () -> Unit) {
    val glow by animateColorAsState(if (drag.zone == zone) GlassInk.well(dark) else Color.Transparent, tween(120), label = "zone")
    Column(modifier.fillMaxWidth().clip(Corners.of(SideSize.corner)).drawBehind { drawRect(glow) }) {
        content()
        if (empty && drag.moving) {
            Row(
                Modifier.fillMaxWidth().height(SideSize.row).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Symbol(if (zone == SideZone.Pinned) ArdiaSymbols.pinFill else ArdiaSymbols.star, size = 18.dp, tint = GlassInk.quietInk(dark))
                Text(zone.name, style = sideText, color = GlassInk.quietInk(dark))
            }
        }
    }
}

@Composable
internal fun DragFace(drag: SideDrag, origin: Offset, dark: Boolean) {
    val load = drag.load?.takeIf { drag.moving } ?: return
    val title = when (load) {
        is SideLoad.Open -> tabTitle(load.tab)
        is SideLoad.Pin -> load.pin.title
    }
    Row(
        Modifier
            .layout { measurable, constraints ->
                val face = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
                layout(0, 0) {
                    val at = drag.at - origin
                    face.place((at.x - face.width / 2f).roundToInt().coerceIn(0, maxOf(0, constraints.maxWidth - face.width)), (at.y - face.height * 0.8f).roundToInt())
                }
            }
            .widthIn(max = 220.dp)
            .height(SideSize.row)
            .dropShadow(Corners.of(SideSize.corner), Shadow(radius = 16.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 4.dp)))
            .clip(Corners.of(SideSize.corner))
            .background(MaterialTheme.colorScheme.surfaceContainerHigh)
            .padding(horizontal = 12.dp)
            .clearAndSetSemantics {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        when (load) {
            is SideLoad.Open -> Favicon(load.tab.faviconUrl, load.tab.url, SideSize.icon)
            is SideLoad.Pin -> PinIcon(load.pin, SideSize.icon, dark)
        }
        Text(title, style = MaterialType.bodyLarge, color = MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
internal fun FavoriteTiles(pins: List<SidePin>, opened: Map<String, Tab>, selectedId: String?, dark: Boolean, actions: LinkActions, drag: SideDrag, land: (SideLoad, SideZone) -> Unit, close: (String) -> Unit, fixed: Int? = null, tall: Dp = SideSize.tile) {
    BoxWithConstraints {
        val columns = fixed ?: (maxWidth / SideSize.tileRoom).toInt().coerceIn(SideSize.TILES, SideSize.MOST_TILES)
        Column(verticalArrangement = Arrangement.spacedBy(SideSize.gap)) {
            pins.chunked(columns).forEach { line ->
                Row(horizontalArrangement = Arrangement.spacedBy(SideSize.gap)) {
                    line.forEach { pin ->
                        val tabs = pin.links.mapNotNull { opened[it.key] }
                        val here = tabs.any { it.id == selectedId }
                        PinPress(pin, SideZone.Favorites, actions, drag, land, tabs.singleOrNull()?.let { { close(it.id) } }, Modifier.weight(1f)) { press ->
                            Box(
                                Modifier.fillMaxWidth().height(tall).graphicsLayer { alpha = if (drag.holds("pin:${pin.key}")) SideSize.FADED else 1f }.clip(Corners.of(SideSize.corner))
                                    .background(GlassInk.well(dark).let { if (here) it.copy(alpha = it.alpha * 2f) else it.copy(alpha = it.alpha * 0.7f) })
                                    .border(1.dp, GlassInk.hairline(dark), Corners.of(SideSize.corner))
                                    .then(press)
                                    .semantics {
                                        selected = here
                                        if (tabs.isNotEmpty()) stateDescription = "Open"
                                    },
                                contentAlignment = Alignment.Center,
                            ) {
                                if (pin.link == null) FolderFace(pin.folder, dark, if (fixed != null) SideSize.mini else SideSize.tiny) else PinIcon(pin, if (fixed != null) SideSize.shelfIcon else SideSize.tileIcon, dark, tabs.firstOrNull()?.faviconUrl)
                                if (tabs.isNotEmpty()) Box(Modifier.align(Alignment.BottomCenter).offset(y = (-3).dp).size(4.dp).background(GlassInk.ink(dark), Corners.pill))
                            }
                        }
                    }
                    repeat(columns - line.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun FolderFace(links: List<SideLink>, dark: Boolean, mini: Dp) {
    val plate = Corners.of(SideSize.folderCorner)
    Column(
        Modifier
            .clearAndSetSemantics {}
            .size(mini * 2 + SideSize.folderGap * 3)
            .background(GlassInk.well(dark), plate)
            .border(1.dp, GlassInk.hairline(dark), plate)
            .padding(SideSize.folderGap),
        verticalArrangement = Arrangement.spacedBy(SideSize.folderGap),
    ) {
        links.take(4).chunked(2).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(SideSize.folderGap)) { pair.forEach { LinkIcon(it.icon, it.url, mini, GlassInk.ink(dark)) } }
        }
    }
}

@Composable
private fun SideRow(
    title: String,
    dark: Boolean,
    press: Modifier,
    lit: Boolean = false,
    quiet: Boolean = false,
    quick: Boolean = false,
    indent: Dp = 0.dp,
    faded: Boolean = false,
    note: String? = null,
    close: (() -> Unit)? = null,
    icon: @Composable () -> Unit,
) {
    val shut = close.takeIf { LocalRowRoom.current }
    Row(
        Modifier
            .padding(start = indent)
            .fillMaxWidth()
            .height(SideSize.row)
            .graphicsLayer { alpha = if (faded) SideSize.FADED else 1f }
            .quickEdge(quick, SideSize.corner)
            .clip(Corners.of(SideSize.corner))
            .background(if (lit) GlassInk.well(dark).let { it.copy(alpha = it.alpha * 1.5f) } else Color.Transparent)
            .then(if (lit) Modifier.border(1.dp, GlassInk.hairline(dark), Corners.of(SideSize.corner)) else Modifier)
            .then(press)
            .semantics { if (lit) selected = true }
            .padding(start = 10.dp, end = if (shut != null) 0.dp else 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box(Modifier.size(26.dp).clearAndSetSemantics {}, contentAlignment = Alignment.Center) { icon() }
        Text(title, Modifier.weight(1f), style = sideText, color = if (quiet) GlassInk.quietInk(dark) else GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (note != null) Text(note, style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark))
        if (shut != null) BarIconButton(ArdiaSymbols.xmark, "Close $title", shut, tint = GlassInk.quietInk(dark), size = 16.dp, width = 38.dp)
    }
}

@Composable
internal fun PinPress(pin: SidePin, from: SideZone, actions: LinkActions, drag: SideDrag, land: (SideLoad, SideZone) -> Unit, close: (() -> Unit)?, modifier: Modifier = Modifier, face: @Composable (Modifier) -> Unit) {
    var menu by remember(pin.key) { mutableStateOf(false) }
    val link = pin.link
    val load = SideLoad.Pin(pin, from)
    Box(modifier) {
        face(
            Modifier
                .clickable(role = Role.Button) {
                    if (link == null) menu = true else actions.open(link.url, link.title, link.key)
                }
                .then(if (link == null) Modifier else Modifier.sideHold(drag, load, { menu = true }, land))
                .semantics { contentDescription = if (link == null) "${pin.title}, folder, ${pin.folder.size} tabs" else pin.title },
        )
        if (link != null) {
            LinkMenu(menu, link.url, link.title, link.key, actions, { menu = false }) {
                pinItems(load, land) { menu = false }
                bookmarkItem({ actions.bookmark(link.url, link.title) }) { menu = false }
                if (close != null) closeItem(close) { menu = false }
            }
        } else {
            ExpressiveMenu(expanded = menu, onDismissRequest = { menu = false }) {
                heading(pin.title, "${pin.folder.size}")
                pin.folder.forEach { inner ->
                    menuItem(
                        text = { Text(inner.title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        leadingIcon = { LinkIcon(inner.icon, inner.url, 20.dp, GlassInk.quietInk(glassDark())) },
                        onClick = {
                            menu = false
                            actions.open(inner.url, inner.title, inner.key)
                        },
                    )
                }
                if (pin.folder.size > 1) {
                    nextGroup()
                    menuItem(text = { Text(PinWords.OPEN_ALL) }, leadingIcon = { Symbol(ArdiaSymbols.plus) }, onClick = {
                        menu = false
                        actions.openAll(pin.folder)
                    })
                }
            }
        }
    }
}

@Composable
internal fun PinIcon(pin: SidePin, size: Dp, dark: Boolean, openIcon: String? = null) {
    val link = pin.link
    Box(Modifier.clearAndSetSemantics {}) {
        if (link != null) {
            LinkIcon(link.icon ?: openIcon, link.url, size, GlassInk.quietInk(dark))
        } else {
            val tint = spaceGroupColor(pin.color)?.let(::parseTone)?.let { Color(it) } ?: GlassInk.quietInk(dark)
            PickedIcon(pin.icon, size, tint) { Symbol(ArdiaSymbols.folderFill, size = size, tint = tint) }
        }
    }
}

@Composable
private fun LinkIcon(icon: String?, url: String, size: Dp, tint: Color) {
    PickedIcon(icon, size, tint) { Favicon(icon?.takeIf(::isWebUrl), url, size) }
}
