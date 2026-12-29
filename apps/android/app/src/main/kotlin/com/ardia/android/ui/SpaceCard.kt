package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.Radius

private object CardSize {
    val markRoom = 170.dp
    val card = ShelfSize.ROW.dp
    val dot = 6.dp
    const val MOST_DOTS = 9
}

object SpaceCardWords {
    fun holds(tabs: Int, pinned: Int): String = GlassBarWords.tabCount(tabs) + if (pinned > 0) ", $pinned pinned" else ""
}

private fun Modifier.actionsTall(state: GlassBarState): Modifier = layout { measurable, constraints ->
    val height = ShelfSize.actions((state.stage?.tiles?.width ?: 0f) / density).dp.roundToPx()
    val placeable = measurable.measure(constraints.copy(minHeight = height, maxHeight = height))
    layout(placeable.width, height) { placeable.place(0, 0) }
}

@Composable
internal fun SpaceCard(browser: Browser, state: GlassBarState, place: BarPlaceNow, space: BarSpace, spaces: List<BarSpace>, holds: String, dark: Boolean, modifier: Modifier, onProfile: (BarProfile) -> Unit, onGo: (BarSpace) -> Unit) {
    val profile = place.profiles.firstOrNull { it.id == space.profileId } ?: place.profile
    val tone = toneOf(space)
    val shape = Corners.of(Radius.card)
    var menu by remember { mutableStateOf(false) }
    BoxWithConstraints(modifier.padding(top = SideSize.gap).fillMaxWidth().height(CardSize.card)) {
        val roomy = maxWidth >= CardSize.markRoom
        Column(
            Modifier
                .matchParentSize()
                .clip(shape)
                .background(Brush.linearGradient(listOf(tone.copy(alpha = 0.62f), tone.copy(alpha = 0.34f))))
                .border(1.dp, GlassInk.hairline(dark), shape)
                .clickable(role = Role.Button, onClickLabel = "Spaces") { menu = true }
                .semantics { stateDescription = holds }
                .padding(start = 14.dp, end = 6.dp, bottom = 7.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            Row(Modifier.height(34.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (roomy) Box(Modifier.clearAndSetSemantics {}) { SpaceMark(space, dark, 24.dp) }
                Text(space.name, Modifier.weight(1f), style = MaterialType.titleMedium, fontWeight = FontWeight.SemiBold, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (space.id != Incognito.ID) ProfileSwitch(browser, state, place, profile, dark, named = { false }, onProfile)
            }
            if (spaces.size in 2..CardSize.MOST_DOTS) {
                Row(Modifier.padding(top = 7.dp).clearAndSetSemantics {}, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                    spaces.forEach { one ->
                        val here = one.id == space.id
                        Box(Modifier.size(if (here) CardSize.dot * 3 else CardSize.dot, CardSize.dot).background(GlassInk.ink(dark).copy(alpha = if (here) 1f else 0.4f), Corners.pill))
                    }
                }
            }
        }
        ExpressiveMenu(expanded = menu, onDismissRequest = { menu = false }) {
            spaces.forEach { one ->
                menuItem(
                    text = { Text(one.name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    leadingIcon = { SpaceMark(one, dark, 24.dp) },
                    selected = if (one.id == space.id) true else null,
                    onClick = {
                        menu = false
                        if (one.id != space.id) onGo(one)
                    },
                )
            }
            nextGroup()
            menuItem(text = { Text(GlassBarWords.CREATE) }, leadingIcon = { Symbol(ArdiaSymbols.plus) }, onClick = {
                menu = false
                state.open(GlassPanel.Create)
            })
        }
    }
}

@Composable
internal fun NewTabCard(browser: Browser, state: GlassBarState, dark: Boolean, reopens: Boolean, modifier: Modifier, onNew: (Rect?) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val frame = remember { mutableStateOf<Rect?>(null) }
    fun ground(): Color = GlassInk.symbolOn(state.toneNow(), dark)
    val ink by remember(state, dark) { derivedStateOf { if (ground().luminance() > 0.3f) GlassInk.deep else GlassInk.onBadge } }
    Box(modifier) {
        Row(
            Modifier
                .fillMaxWidth()
                .actionsTall(state)
                .onGloballyPositioned { frame.value = it.rootRect() }
                .clip(Corners.of(Radius.card))
                .drawBehind { drawRect(ground()) }
                .combinedClickable(role = Role.Button, onLongClickLabel = "More", onLongClick = { menu = true }) { onNew(frame.value) }
                .semantics(mergeDescendants = true) { contentDescription = GlassBarWords.NEW_TAB },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        ) {
            Symbol(ArdiaSymbols.plus, size = 22.dp, tint = ink)
            Text(GlassBarWords.NEW_TAB, style = MaterialType.titleMedium, fontWeight = FontWeight.SemiBold, color = ink, maxLines = 1, softWrap = false)
        }
        NewTabMenu(browser, state, menu, reopens) { menu = false }
    }
}
