package com.ardia.android.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.ardia.design.Corners

private object PictureSize {
    val tall = 128.dp
    val phoneWide = 60.dp
    val phoneTall = 112.dp
}

private class PictureInk(val card: Color, val line: Color, val lit: Color, val quiet: Color)

@Composable
internal fun <T> PictureGroup(header: String, choices: List<T>, chosen: T, label: (T) -> String, footer: String? = null, onChoose: (T) -> Unit, picture: @Composable (T) -> Unit) {
    SettingsGroup(header = header, footer = footer) {
        custom {
            Row(
                Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 12.dp).selectableGroup().semantics { contentDescription = header },
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                choices.forEach { one -> Specimen(label(one), one == chosen, Modifier.weight(1f), { onChoose(one) }) { picture(one) } }
            }
        }
    }
}

@Composable
private fun PhonePicture(draw: DrawScope.(PictureInk) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    fun shade(amount: Float) = lerp(scheme.surface.copy(alpha = 1f), scheme.onSurface.copy(alpha = 1f), amount)
    val ink = PictureInk(shade(0.24f), shade(0.8f), scheme.primary, shade(0.42f))
    Box(
        Modifier.fillMaxWidth().height(PictureSize.tall).clip(Corners.control).background(scheme.onSurface.copy(alpha = 0.05f)),
        contentAlignment = Alignment.Center,
    ) {
        Canvas(
            Modifier.size(PictureSize.phoneWide, PictureSize.phoneTall).clip(Corners.control).background(shade(0.08f))
                .border(1.dp, shade(0.35f), Corners.control),
        ) { draw(ink) }
    }
}

private fun DrawScope.block(color: Color, x: Float, y: Float, wide: Float, tall: Float, corner: Float = 2f) =
    drawRoundRect(color, Offset(x.dp.toPx(), y.dp.toPx()), Size(wide.dp.toPx(), tall.dp.toPx()), CornerRadius(corner.dp.toPx()))

private fun DrawScope.pageCard(ink: PictureInk, x: Float, y: Float, wide: Float, tall: Float, line: Color) {
    block(ink.quiet, x - 0.5f, y - 0.5f, wide + 1f, tall + 1f, 5f)
    block(ink.card, x, y, wide, tall, 4.5f)
    block(line, x + 4f, y + 5f, wide * 0.5f, 2.5f, 1.2f)
    block(ink.quiet, x + 4f, y + 10f, wide - 8f, 2.5f, 1.2f)
}

@Composable
internal fun TabViewPicture(grid: Boolean) = PhonePicture { ink ->
    fun named(x: Float, y: Float, wide: Float, line: Color) {
        block(line, x + 1f, y, 4f, 4f, 2f)
        block(line, x + 7f, y + 0.8f, wide, 2.4f, 1.2f)
    }
    block(ink.line, 5f, 8f, 14f, 3f, 1.5f)
    if (grid) {
        repeat(4) {
            val x = 5f + it % 2 * 26f
            val y = 17.5f + it / 2 * 39f
            named(x, y, 11f, if (it == 0) ink.lit else ink.line)
            pageCard(ink, x, y + 6.5f, 24f, 29f, ink.line)
        }
    } else {
        repeat(3) {
            val x = -24f + it * 37f
            named(x, 17.5f, 15f, if (it == 1) ink.lit else ink.line)
            pageCard(ink, x, 25f, 34f, 58f, ink.line)
        }
        repeat(5) { block(if (it == 2) ink.lit else ink.quiet, 15f + it * 6.5f, 88f, 4f, 4f, 2f) }
    }
    block(ink.quiet, 5f, 98f, 14f, 7f, 3.5f)
    block(ink.quiet, 21f, 98f, 24f, 7f, 3.5f)
    block(ink.quiet, 47f, 98f, 8f, 7f, 3.5f)
}

@Composable
internal fun SidebarPicture(side: SidebarSide, layout: SidebarLayout) = PhonePicture { ink ->
    val left = side == SidebarSide.Left
    val pane = if (left) 5f else 30f
    val page = if (left) 34f else 5f
    pageCard(ink, page, 7f, 21f, 63f, ink.line)
    block(ink.card, page, 74f, 21f, 20f, 4f)
    repeat(6) { block(ink.lit.copy(alpha = 0.6f), page + 2f + (it % 3) * 6f, 76.5f + (it / 3) * 8f, 5f, 6.5f, 2f) }
    repeat(4) { block(ink.quiet, page + it * 5.5f, 97f, 4.5f, 7f, 1.8f) }
    fun rows(from: Float, count: Int, lit: Int = -1) = repeat(count) {
        val y = from + it * 7f
        if (it == lit) block(ink.quiet, pane - 1f, y - 2f, 27f, 7f, 2f)
        block(if (it == lit) ink.lit else ink.line, pane + 1f, y, 3f, 3f, 1f)
        block(if (it == lit) ink.lit else ink.line, pane + 6f, y + 0.3f, 15f, 2.4f, 1.2f)
    }
    fun space(y: Float) {
        block(ink.lit.copy(alpha = 0.45f), pane, y, 25f, 14f, 3f)
        block(ink.line, pane + 3f, y + 3.5f, 12f, 2.4f, 1.2f)
        block(ink.line, pane + 3f, y + 9f, 5f, 1.8f, 0.9f)
    }
    fun divider(y: Float) = block(ink.quiet, pane + 2f, y, 21f, 0.8f, 0.4f)
    if (layout == SidebarLayout.Bottom) {
        rows(33f, 3, lit = 2)
        divider(54f)
        rows(58f, 2)
        space(74f)
    } else {
        space(7f)
        rows(27f, 2)
        divider(41f)
        rows(47f, 3, lit = 2)
    }
    block(ink.line, pane, 91f, 25f, 13f, 3f)
}
