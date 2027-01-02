package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absoluteOffset
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius
import kotlin.math.roundToInt

object ShelfSize {
    const val ICON = 54f
    const val PAD = 10f
    const val GAP = 8f
    const val EDGE = 12f
    const val ACTION = 52f
    const val ROW = 2 * PAD + ICON
    private const val LEAST_ACTION = 40f
    private const val SHORT = 560f
    private const val MOST_COLUMNS = 5
    private const val MOST_LINES = 2

    fun columns(width: Float): Int = ((width - 2 * PAD + GAP) / (ICON + GAP)).toInt().coerceIn(2, MOST_COLUMNS)

    fun lines(count: Int, width: Float, tall: Float): Int {
        val columns = columns(width)
        return if (tall < SHORT) 1 else ((count + columns - 1) / columns).coerceIn(1, MOST_LINES)
    }

    fun actionLines(width: Float): Int = if (width >= SideTile.COUNT * LEAST_ACTION + (SideTile.COUNT - 1) * GAP) 1 else 2

    fun actions(width: Float): Float = actionLines(width).let { it * ACTION + (it - 1) * GAP }

    fun height(favorites: Int?, width: Float, tall: Float): Float {
        val below = actions(width)
        if (favorites == null) return below
        val lines = lines(favorites, width, tall)
        return 2 * PAD + lines * ICON + (lines - 1) * GAP + EDGE + below
    }
}

@Composable
internal fun SideShelf(browser: Browser, state: GlassBarState) {
    if (state.panel != GlassPanel.Tabs) return
    val stage = state.stage ?: return
    val dark = glassDark()
    val density = LocalDensity.current
    val drag = state.sideDrag
    val space = rememberBarPlace(browser).space
    val incognito = space.id == Incognito.ID
    val line = rememberSpaceLine(browser, space, here = true) { leaveSide(browser, state) }
    val width = stage.tiles.width / density.density
    SideEffect {
        state.shelved = if (incognito) null else line.pins.favorites.size
        if (incognito) drag.edges = drag.edges.copy(favorites = Rect.Zero)
    }
    Column(
        Modifier
            .absoluteOffset { IntOffset(stage.tiles.left.roundToInt(), stage.tiles.top.roundToInt()) }
            .size(with(density) { stage.tiles.size.toDpSize() })
            .graphicsLayer {
                val share = state.sideShare()
                alpha = share * share
                translationY = (1f - share) * size.height * 0.5f
            },
        verticalArrangement = Arrangement.spacedBy(ShelfSize.EDGE.dp, Alignment.Bottom),
    ) {
        if (!incognito) key(space.id) {
            val shape = Corners.of(Radius.card)
            Box(
                Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .onGloballyPositioned { drag.edges = drag.edges.copy(favorites = it.boundsInRoot()) }
                    .clip(shape)
                    .background(GlassInk.well(dark).let { it.copy(alpha = it.alpha * 0.7f) })
                    .drawBehind { if (drag.zone == SideZone.Favorites) drawRect(GlassInk.well(dark)) }
                    .border(1.dp, GlassInk.hairline(dark), shape)
                    .semantics { contentDescription = SideZone.Favorites.name },
            ) {
                if (line.pins.favorites.isEmpty()) {
                    Row(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally)) {
                        Symbol(ArdiaSymbols.star, size = 18.dp, tint = GlassInk.quietInk(dark))
                        Text("Drag favorites here", style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark), textAlign = TextAlign.Start)
                    }
                } else {
                    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(ShelfSize.PAD.dp)) {
                        FavoriteTiles(line.pins.favorites, line.opened, line.selectedId, dark, line.actions, drag, line.land, browser::closeTab, ShelfSize.columns(width), ShelfSize.ICON.dp)
                    }
                }
            }
        }
        ShelfActions(browser, state, dark, ShelfSize.actionLines(width))
    }
    DragFace(drag, Offset.Zero, dark)
}

@Composable
private fun ShelfActions(browser: Browser, state: GlassBarState, dark: Boolean, lines: Int) {
    val still = LocalReduceMotion.current
    val incognito by browser.incognito.collectAsState()
    val running by browser.downloads.active.collectAsState()
    val dot = rememberUpdateDot()
    Column(verticalArrangement = Arrangement.spacedBy(ShelfSize.GAP.dp)) {
        SideTile.shown(browser.engine.separatesPrivatePages).chunked(SideTile.COUNT / lines).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(ShelfSize.GAP.dp)) {
                row.forEach { tile ->
                    SideButton(
                        tile.icon, tile.label, dark, { tile.press(browser, state, still) },
                        Modifier.weight(1f).height(ShelfSize.ACTION.dp),
                        lit = tile == SideTile.Incognito && incognito,
                        dot = tile == SideTile.Settings && dot,
                        running = running.takeIf { tile == SideTile.Downloads && it.isNotEmpty() },
                    )
                }
            }
        }
    }
}
