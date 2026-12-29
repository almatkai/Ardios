package com.ardia.android.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import com.ardia.android.browse.TabNames
import com.ardia.android.glass.GlassDialog
import com.ardia.android.glass.GlassField
import com.ardia.android.glass.GlassTextButton
import com.ardia.android.theme.MaterialType
import com.ardia.mobile.Tab

object TabNameWords {
    const val RENAME = "Rename Tab"
    const val NAME = "Name"
    const val SAVE = "Save"
    const val CANCEL = "Cancel"
    const val HINT = "Leave it empty to show the page title"
}

internal fun pageTitle(tab: Tab): String = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } }

internal fun tabTitle(tab: Tab): String = TabNames.nameOf(tab) ?: pageTitle(tab)

@Composable
internal fun TabNameDialog(tab: Tab, onDismiss: () -> Unit) {
    var name by remember(tab.id) { mutableStateOf(tabTitle(tab)) }
    val focus = remember { FocusRequester() }
    val save = {
        TabNames.rename(tab, name)
        onDismiss()
    }
    LaunchedEffect(tab.id) {
        repeat(2) { withFrameNanos { } }
        focus.requestFocus()
    }
    GlassDialog(
        onDismissRequest = onDismiss,
        title = { Text(TabNameWords.RENAME, style = MaterialType.titleLarge) },
        text = {
            GlassField(
                value = name,
                onValueChange = { name = it.take(TabNames.LONGEST) },
                modifier = Modifier.fillMaxWidth().focusRequester(focus),
                singleLine = true,
                placeholder = { Text(pageTitle(tab), maxLines = 1) },
                supportingText = { Text(TabNameWords.HINT) },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { save() }),
            )
        },
        confirmButton = { GlassTextButton(onClick = save) { Text(TabNameWords.SAVE) } },
        dismissButton = { GlassTextButton(onClick = onDismiss) { Text(TabNameWords.CANCEL) } },
    )
}
