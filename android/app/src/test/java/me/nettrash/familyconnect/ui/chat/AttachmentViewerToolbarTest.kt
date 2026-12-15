/*
 * AttachmentViewerToolbarTest.kt
 * Family Connect (Android)
 *
 * Viewer chrome, share parity, and guarding the selected page.
 */

package me.nettrash.familyconnect.ui.chat

import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.google.common.truth.Truth.assertThat
import me.nettrash.familyconnect.data.repo.PhotoCopyAvailability
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "en-rUS-w480dp-h800dp")
class AttachmentViewerToolbarTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun `counter stays centered in the top row at 360 dp`() {
        showToolbar(width = 360, fontScale = 1f)
        val close = compose.onNodeWithContentDescription("Close").fetchSemanticsNode().boundsInRoot
        val share = compose.onNodeWithContentDescription("Share").fetchSemanticsNode().boundsInRoot
        val copy = compose.onNodeWithContentDescription("Copy image").fetchSemanticsNode().boundsInRoot
        val save = compose.onNodeWithContentDescription("Save").fetchSemanticsNode().boundsInRoot
        val counter = compose.onNodeWithText("2 of 5").fetchSemanticsNode().boundsInRoot
        assertThat(counter.center.x).isWithin(1f).of((close.center.x + share.center.x) / 2)
        assertThat(counter.left).isGreaterThan(copy.right)
        assertThat(counter.right).isLessThan(save.left)
        assertThat(counter.top).isLessThan(share.bottom)
    }

    @Test
    fun `counter is centered below the actions on compact screens with larger text`() {
        showToolbar(width = 240, fontScale = 2f, label = "10 of 10")
        val close = compose.onNodeWithContentDescription("Close").fetchSemanticsNode().boundsInRoot
        val share = compose.onNodeWithContentDescription("Share").fetchSemanticsNode().boundsInRoot
        val counter = compose.onNodeWithText("10 of 10").fetchSemanticsNode().boundsInRoot
        assertThat(counter.center.x).isWithin(1f).of((close.center.x + share.center.x) / 2)
        assertThat(counter.top).isGreaterThan(share.bottom)
    }

    @Test
    fun `share remains callable with no copy control`() {
        var shares = 0
        showToolbar(width = 280, fontScale = 1f, availability = null, onShare = { shares++ })
        compose.onNodeWithContentDescription("Copy image").assertDoesNotExist()
        compose.onNodeWithContentDescription("Share").performClick()
        compose.runOnIdle { assertThat(shares).isEqualTo(1) }
    }

    @Test
    fun `known animation hides Copy and never disables Share`() {
        var shares = 0
        showToolbar(width = 280, fontScale = 1f, availability = PhotoCopyAvailability.Animated, onShare = { shares++ })
        compose.onNodeWithContentDescription("Copy image").assertDoesNotExist()
        compose.onNodeWithContentDescription("Share").performClick()
        compose.runOnIdle { assertThat(shares).isEqualTo(1) }
    }

    @Test
    fun `a missing still disables only Copy`() {
        var shares = 0
        showToolbar(width = 280, fontScale = 1f, availability = PhotoCopyAvailability.Unavailable, onShare = { shares++ })
        compose.onNodeWithContentDescription("Copy image").assertIsNotEnabled()
        compose.onNodeWithContentDescription("Share").performClick()
        compose.runOnIdle { assertThat(shares).isEqualTo(1) }
    }

    @Test
    fun `a transfer cannot publish after paging or returning to the same index`() {
        val original = ViewerCopySelection(page = 0)
        val next = ViewerCopySelection(page = 1)
        val returned = ViewerCopySelection(page = 0)
        assertThat(original.isCurrent(original, current = 0, settled = 0, scrolling = false)).isTrue()
        assertThat(original.isCurrent(original, current = 0, settled = 0, scrolling = true)).isFalse()
        assertThat(original.isCurrent(original, current = 1, settled = 0, scrolling = false)).isFalse()
        assertThat(original.isCurrent(next, current = 1, settled = 1, scrolling = false)).isFalse()
        assertThat(original.isCurrent(returned, current = 0, settled = 0, scrolling = false)).isFalse()
    }

    private fun showToolbar(
        width: Int,
        fontScale: Float,
        availability: PhotoCopyAvailability? = PhotoCopyAvailability.Still,
        label: String = "2 of 5",
        onShare: () -> Unit = {},
    ) {
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, fontScale)) {
                AttachmentViewerToolbar(
                    modifier = Modifier.width(width.dp),
                    counter = label,
                    copyAvailability = availability,
                    transferring = false,
                    offersGallery = true,
                    onCopy = {},
                    onShare = onShare,
                    onSave = {},
                    onDismiss = {},
                )
            }
        }
    }
}
