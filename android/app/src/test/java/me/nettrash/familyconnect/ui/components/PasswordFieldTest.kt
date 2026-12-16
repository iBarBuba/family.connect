/*
 * PasswordFieldTest.kt
 * Family Connect (Android)
 *
 * The one password field (#190): Material's secure field over a String
 * model. Pinned here: what is typed reaches the model, each text once; the
 * keyboard's action key sees the last keystroke; autofill is told password
 * or NEW password; the show/hide button really shows; the text starts from
 * the model.
 */

package me.nettrash.familyconnect.ui.components

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.input.ImeAction
import com.google.common.truth.Truth.assertThat
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class PasswordFieldTest {

    @get:Rule
    val compose = createComposeRule()

    private fun field() = compose.onNodeWithTag("password")

    /**
     * The text the field lays out — what is drawn. Not EditableText: that
     * carries the real text even while hidden, for accessibility to mask
     * by the node's password flag.
     */
    private fun shownText(): String {
        val layouts = mutableListOf<TextLayoutResult>()
        val getLayout = field().fetchSemanticsNode().config[SemanticsActions.GetTextLayoutResult]
        assertThat(getLayout.action?.invoke(layouts)).isTrue()
        return layouts.single().layoutInput.text.text
    }

    @Test
    fun `what is typed reaches the model, each text once`() {
        var model by mutableStateOf("")
        val reports = mutableListOf<String>()
        compose.setContent {
            PasswordField(
                value = model,
                onValueChange = { reports += it; model = it },
                label = "Password",
                modifier = Modifier.testTag("password"),
            )
        }
        field().performTextInput("hunter")
        field().performTextInput("22")
        compose.runOnIdle {
            assertThat(model).isEqualTo("hunter22")
            assertThat(reports).containsExactly("hunter", "hunter22").inOrder()
        }
    }

    @Test
    fun `the keyboard's action key sees the last keystroke, and it is not reported twice`() {
        var model by mutableStateOf("")
        val reports = mutableListOf<String>()
        val seenByAction = mutableListOf<String>()
        compose.setContent {
            PasswordField(
                value = model,
                onValueChange = { reports += it; model = it },
                label = "Password",
                modifier = Modifier.testTag("password"),
                imeAction = ImeAction.Go,
                onImeAction = { seenByAction += model },
            )
        }
        field().performTextInput("hunter22")
        field().performImeAction()
        compose.runOnIdle {
            assertThat(seenByAction).containsExactly("hunter22")
            // The sign-in screen clears its error on every report: a second
            // one after the action would wipe what the submit just said.
            assertThat(reports).containsExactly("hunter22")
        }
    }

    @Test
    fun `autofill is told a password, or a new one where one is chosen`() {
        var type by mutableStateOf(ContentType.Password)
        compose.setContent {
            PasswordField(
                value = "",
                onValueChange = {},
                label = "Password",
                modifier = Modifier.testTag("password"),
                contentType = type,
            )
        }
        assertThat(field().fetchSemanticsNode().config.getOrNull(SemanticsProperties.ContentType))
            .isEqualTo(ContentType.Password)
        type = ContentType.NewPassword
        compose.waitForIdle()
        assertThat(field().fetchSemanticsNode().config.getOrNull(SemanticsProperties.ContentType))
            .isEqualTo(ContentType.NewPassword)
    }

    @Test
    fun `it starts from the model, hidden until shown`() {
        var visible by mutableStateOf(false)
        compose.setContent {
            PasswordField(
                value = "hunter22",
                onValueChange = {},
                label = "Password",
                modifier = Modifier.testTag("password"),
                visible = visible,
            )
        }
        assertThat(shownText()).isEqualTo("\u2022".repeat("hunter22".length))
        assertThat(field().fetchSemanticsNode().config.getOrNull(SemanticsProperties.Password)).isNotNull()
        visible = true
        compose.waitForIdle()
        assertThat(shownText()).isEqualTo("hunter22")
    }
}
