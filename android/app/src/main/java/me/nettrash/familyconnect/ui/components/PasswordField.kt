/*
 * PasswordField.kt
 * Family Connect (Android)
 *
 * Every password the app asks for (#190): sign-in and registration, the
 * current, new and repeated password when setting one, and the password
 * that confirms deleting the account. Compose 1.13 deprecated the
 * VisualTransformation the fields hid their text with; Material's
 * OutlinedSecureTextField replaces it, and it also
 *
 *  - shows the last character typed for a moment only when the phone's own
 *    "Show passwords" setting is on, as an Android password field does;
 *  - offers no Cut or Copy;
 *  - tells autofill it is a password ([contentType] narrows that to a NEW
 *    password where one is being chosen, so a password manager offers to
 *    generate one).
 *
 * The secure field holds its text in a TextFieldState; the screens keep a
 * plain String, so this carries one to the other. The field starts from
 * [value] and then owns the text, reporting each change to [onValueChange]
 * once. Nothing writes the model back into a field already showing: no
 * screen changes a password from outside while its field is up (each is
 * cleared as its dialog closes), and an echo arriving a frame late would
 * otherwise overwrite what was typed since. To start again, key the field.
 *
 * The state is remembered, not saved: a password has no place in the saved
 * instance state, which can outlive the process on disk.
 */

package me.nettrash.familyconnect.ui.components

import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType

@Composable
fun PasswordField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    /** Shown in the clear: the field's own show/hide button, where it has one. */
    visible: Boolean = false,
    contentType: ContentType = ContentType.Password,
    imeAction: ImeAction = ImeAction.Default,
    /** The keyboard's action key, when it should do more than move on. */
    onImeAction: (() -> Unit)? = null,
    trailingIcon: (@Composable () -> Unit)? = null,
    isError: Boolean = false,
    supportingText: (@Composable () -> Unit)? = null,
) {
    val state = remember { TextFieldState(value) }
    val latest = rememberUpdatedState(onValueChange)
    val sink = remember { ReportOnce(value) { latest.value(it) } }
    LaunchedEffect(state) {
        snapshotFlow { state.text.toString() }.collect(sink::report)
    }
    OutlinedSecureTextField(
        state = state,
        modifier = modifier.semantics { this.contentType = contentType },
        enabled = enabled,
        label = { Text(label) },
        trailingIcon = trailingIcon,
        supportingText = supportingText,
        isError = isError,
        textObfuscationMode = if (visible) TextObfuscationMode.Visible else TextObfuscationMode.RevealLastTyped,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = imeAction),
        onKeyboardAction = onImeAction?.let { action ->
            // The last keystroke reaches the model first: the action reads it.
            KeyboardActionHandler {
                sink.report(state.text.toString())
                action()
            }
        },
    )
}

/**
 * Hands each text to the model once: the snapshot flow and the keyboard's
 * action key can both see the same text, and a second report is not
 * harmless — the sign-in screen's clears the error a submit just set.
 */
private class ReportOnce(private var last: String, private val onValueChange: (String) -> Unit) {
    fun report(text: String) {
        if (text == last) return
        last = text
        onValueChange(text)
    }
}
