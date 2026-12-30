package com.ardia.android.sync

import android.content.ClipboardManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.ardia.android.glass.GlassDialog
import com.ardia.android.glass.GlassField
import com.ardia.android.glass.GlassTextButton
import com.ardia.android.theme.MaterialType

@Composable
fun SyncCodeEntry(sync: AndroidSync, onDone: () -> Unit) {
    val context = LocalContext.current
    var typed by remember { mutableStateOf("") }
    val code = remember(typed) { SyncCodeText.clean(typed) }
    val whole = remember(code) { sync.isWholeLinkCode(code) }
    GlassDialog(
        onDismissRequest = onDone,
        title = { Text("Enter Code") },
        text = {
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("On your computer, click Copy Code under the picture, send it to this phone, and paste it here within 2 minutes.")
                GlassField(
                    value = typed,
                    onValueChange = { typed = it.take(SyncCodeText.LONGEST) },
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 3,
                    maxLines = 5,
                    textStyle = MaterialType.bodyMedium.copy(fontFamily = FontFamily.Monospace),
                    placeholder = { Text("ardios-link:…") },
                    isError = code.isNotEmpty() && !whole,
                    keyboardOptions = KeyboardOptions(
                        capitalization = KeyboardCapitalization.None,
                        autoCorrectEnabled = false,
                        keyboardType = KeyboardType.Password,
                        imeAction = ImeAction.Done,
                    ),
                )
                if (code.isNotEmpty() && !whole) {
                    Text(if (sync.isLinkCode(code)) "Part of the code is missing. Copy all of it again." else "This isn’t a code from Connect a Device.")
                }
            }
        },
        confirmButton = {
            if (code.isEmpty()) {
                GlassTextButton(onClick = {
                    val clipboard = context.getSystemService(ClipboardManager::class.java)
                    val pasted = clipboard?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString()
                    typed = pasted.orEmpty().take(SyncCodeText.LONGEST)
                }) { Text("Paste") }
            } else {
                GlassTextButton(enabled = whole, onClick = {
                    sync.useLink(code)
                    onDone()
                }) { Text("Connect") }
            }
        },
        dismissButton = { GlassTextButton(onClick = onDone) { Text("Cancel") } },
    )
}

internal object SyncCodeText {
    const val LONGEST = 8 * 1024

    fun clean(text: String): String = text.filterNot(Char::isWhitespace)
}
