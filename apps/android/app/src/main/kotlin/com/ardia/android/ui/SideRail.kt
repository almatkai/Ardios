package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.setTabGroupCollapsed
import com.ardia.android.theme.GlassInk
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.sidebarLeft

private object RailSize {
    val cell = 48.dp
    val button = 44.dp
    val corner = 14.dp
    val side = 8.dp
    const val FAVORITES_SHARE = 0.27f
    const val PINS_SHARE = 0.24f
}

@Composable
internal fun SideRail(browser: Browser, state: GlassBarState, dark: Boolean, onRight: Boolean, onExpand: () -> Unit) {
    val space = rememberBarPlace(browser).space
    val rising = SidebarLayout.of(browser.store.settingValues.collectAsState().value) == SidebarLayout.Bottom
    val line = rememberSpaceLine(browser, space, here = true) { leaveSide(browser, state) }
    val drag = remember { SideDrag() }
    val origin = remember { mutableStateOf(Offset.Zero) }
    val anchors = LocalSearchAnchors.current
    val incognito = space.id == Incognito.ID
    val list = rememberLazyListState(SideList.firstShown(line.cells.indexOfFirst { it is SideCell.Open && it.tab.id == line.selectedId }, line.cells.size, rising))
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .onGloballyPositioned { origin.value = it.positionInRoot() }
            .windowInsetsPadding(WindowInsets.systemBars.union(WindowInsets.displayCutout).only(WindowInsetsSides.Vertical + if (onRight) WindowInsetsSides.Right else WindowInsetsSides.Left)),
    ) {
        val tall = maxHeight
        val favorites: @Composable () -> Unit = {
            RailPins(line.pins.favorites, line, dark, drag, SideZone.Favorites, browser, Modifier.heightIn(max = tall * RailSize.FAVORITES_SHARE))
        }
        val pinned: @Composable () -> Unit = {
            RailPins(line.pins.pinned, line, dark, drag, SideZone.Pinned, browser, Modifier.heightIn(max = tall * RailSize.PINS_SHARE))
        }
        val newTab: @Composable () -> Unit = {
            SideButton(ArdiaSymbols.plus, GlassBarWords.NEW_TAB, dark, { startTab(browser, state, anchors, null) }, Modifier.padding(vertical = 4.dp).size(RailSize.button))
        }
        val tabs: @Composable ColumnScope.() -> Unit = {
            LazyColumn(Modifier.weight(1f).fillMaxWidth(), list, verticalArrangement = if (rising) Arrangement.Bottom else Arrangement.Top, horizontalAlignment = Alignment.CenterHorizontally) {
                items(line.cells, key = ::keyOf) { RailCell(it, line, dark, incognito, drag, browser, state) }
            }
        }
        val pinnedEdge = Modifier.fillMaxWidth().onGloballyPositioned { drag.edges = drag.edges.copy(pinned = it.positionInRoot().y, rising = rising) }
        val openEdge = Modifier.fillMaxWidth().onGloballyPositioned { drag.edges = drag.edges.copy(open = it.positionInRoot().y) }
        Column(Modifier.fillMaxSize().padding(horizontal = RailSize.side), horizontalAlignment = Alignment.CenterHorizontally) {
            SideButton(ArdiaSymbols.sidebarLeft, "Expand Sidebar", dark, onExpand, Modifier.padding(top = 8.dp, bottom = 4.dp).size(RailSize.button), flipped = onRight)
            if (rising) {
                tabs()
                Box(openEdge) { if (line.pins.pinned.isNotEmpty()) SideDivider(dark, Modifier) }
                pinned()
                Box(pinnedEdge) { if (line.pins.favorites.isNotEmpty()) SideDivider(dark, Modifier) }
                favorites()
            } else {
                favorites()
                Box(pinnedEdge) { if (line.pins.favorites.isNotEmpty()) SideDivider(dark, Modifier) }
                pinned()
                Box(openEdge) { if (line.pins.pinned.isNotEmpty()) SideDivider(dark, Modifier) }
                tabs()
            }
            newTab()
            Box(
                Modifier.size(RailSize.cell).clip(Corners.of(RailSize.corner))
                    .clickable(role = Role.Button) { state.open(GlassPanel.Spaces) }
                    .semantics {
                        contentDescription = "Space"
                        stateDescription = space.name
                    },
                contentAlignment = Alignment.Center,
            ) { SpaceMark(space, dark, 26.dp) }
        }
    }
    DragFace(drag, origin.value, dark)
}

@Composable
private fun RailPins(pins: List<SidePin>, line: SpaceLine, dark: Boolean, drag: SideDrag, zone: SideZone, browser: Browser, modifier: Modifier) {
    Column(modifier.verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally) {
        pins.forEach { pin ->
            key(pin.key) {
                val tabs = pin.links.mapNotNull { line.opened[it.key] }
                PinPress(pin, zone, line.actions, drag, line.land, tabs.singleOrNull()?.let { { browser.closeTab(it.id) } }) { press ->
                    RailFace(press, dark, line.isLit(pin), drag.holds("pin:${pin.key}"), open = tabs.isNotEmpty()) { PinIcon(pin, SideSize.icon, dark, tabs.firstOrNull()?.faviconUrl) }
                }
            }
        }
    }
}

@Composable
private fun RailCell(cell: SideCell, line: SpaceLine, dark: Boolean, incognito: Boolean, drag: SideDrag, browser: Browser, state: GlassBarState) {
    when (cell) {
        is SideCell.Open -> OpenPress(cell.tab, incognito, drag, line.land, { browser.closeTab(cell.tab.id) }, { browser.addBookmark(cell.tab) }, {
            leaveSide(browser, state)
            browser.showTab(cell.tab.id)
        }) { press ->
            RailFace(press.semantics { contentDescription = tabTitle(cell.tab) }, dark, cell.tab.id == line.selectedId, drag.holds(SideLoad.Open(cell.tab).id), quick = cell.tab.isQuick) {
                Favicon(cell.tab.faviconUrl, cell.tab.url, SideSize.icon, isPrivate = cell.tab.isPrivate)
            }
        }
        is SideCell.Folder -> RailFace(
            Modifier.clickable(role = Role.Button) { browser.setTabGroupCollapsed(cell.group.id, !cell.group.collapsed) }
                .semantics {
                    contentDescription = "${cell.group.name}, folder"
                    stateDescription = if (cell.group.collapsed) "Collapsed" else "Expanded"
                },
            dark, lit = false, faded = false,
        ) { Symbol(if (cell.group.collapsed) ArdiaSymbols.folderFill else ArdiaSymbols.chevronDown, size = 20.dp, tint = GlassInk.ink(dark)) }
    }
}

@Composable
private fun RailFace(press: Modifier, dark: Boolean, lit: Boolean, faded: Boolean, open: Boolean = false, quick: Boolean = false, icon: @Composable () -> Unit) {
    val shape = Corners.of(RailSize.corner)
    Box(
        Modifier
            .size(RailSize.cell)
            .graphicsLayer { alpha = if (faded) SideSize.FADED else 1f }
            .quickEdge(quick, RailSize.corner)
            .clip(shape)
            .background(if (lit) GlassInk.well(dark).let { it.copy(alpha = it.alpha * 1.5f) } else Color.Transparent)
            .then(if (lit) Modifier.border(1.dp, GlassInk.hairline(dark), shape) else Modifier)
            .then(press)
            .semantics { if (lit) selected = true },
        contentAlignment = Alignment.Center,
    ) {
        icon()
        if (open) Box(Modifier.align(Alignment.BottomCenter).offset(y = (-4).dp).size(4.dp).background(GlassInk.ink(dark), Corners.pill))
    }
}
