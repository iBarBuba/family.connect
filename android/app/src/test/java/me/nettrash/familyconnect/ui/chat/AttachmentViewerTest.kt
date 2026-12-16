/*
 * AttachmentViewerTest.kt
 * Family Connect (Android)
 *
 * The viewer became a pager over a message's media. This pins the part
 * a reader can see without a real image cache: opened on an album's
 * second item it says so, a lone photo says nothing, Share and Save hand
 * back the page SHOWING rather than the first — Save with where to (#138)
 * — and Close still closes.
 *
 * A local Robolectric Compose test, not an instrumented one — same
 * reasoning as the rest of app/src/test.
 */

package me.nettrash.familyconnect.ui.chat

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.google.common.truth.Truth.assertThat
import me.nettrash.familyconnect.data.net.dto.AttachmentDto
import me.nettrash.familyconnect.testutil.FakeAttachmentApi
import me.nettrash.familyconnect.ui.components.AttachmentAlbum
import me.nettrash.familyconnect.util.AttachmentSaving
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class AttachmentViewerTest {

    @get:Rule
    val compose = createComposeRule()

    private val three = listOf(
        FakeAttachmentApi.attachment(id = 1, kind = "photo"),
        FakeAttachmentApi.attachment(id = 2, kind = "photo"),
        FakeAttachmentApi.attachment(id = 3, kind = "photo"),
    )

    @Test
    fun openedOnTheSecondOfThreeItSaysSo() {
        compose.setContent {
            AttachmentViewer(
                album = AttachmentAlbum(three, index = 1),
                streamUrl = { null },
                onShare = {},
                onSave = { _, _ -> },
                onDismiss = {},
            )
        }

        compose.onNodeWithText("2 of 3").assertIsDisplayed()
    }

    @Test
    fun aLonePhotoHasNoPageLabel() {
        compose.setContent {
            AttachmentViewer(
                album = AttachmentAlbum(three.take(1), index = 0),
                streamUrl = { null },
                onShare = {},
                onSave = { _, _ -> },
                onDismiss = {},
            )
        }

        compose.onNodeWithText("1 of 1").assertDoesNotExist()
    }

    @Test
    fun shareAndSaveActOnThePageShowing() {
        var shared: AttachmentDto? = null
        var saved: Pair<AttachmentDto, AttachmentSaving.Action>? = null
        compose.setContent {
            AttachmentViewer(
                album = AttachmentAlbum(three, index = 2),
                streamUrl = { null },
                onShare = { shared = it },
                onSave = { attachment, action -> saved = attachment to action },
                onDismiss = {},
            )
        }

        compose.onNodeWithContentDescription("Share").performClick()
        assertThat(shared).isEqualTo(three[2])

        // A photo: Save is a menu of the gallery and the system's save screen (#138).
        compose.onNodeWithContentDescription("Save").performClick()
        compose.onNodeWithText("Save to gallery").performClick()
        assertThat(saved).isEqualTo(three[2] to AttachmentSaving.Action.GALLERY)

        compose.onNodeWithContentDescription("Save").performClick()
        compose.onNodeWithText("Save to…").performClick()
        assertThat(saved).isEqualTo(three[2] to AttachmentSaving.Action.SAVE_TO)
    }

    @Test
    fun aStickerSavesStraightToTheSaveScreen() {
        // The gallery does not take a sticker (#138): the button IS Save to…,
        // with no menu of one in between.
        val sticker = AttachmentDto(
            id = 9, kind = AttachmentDto.KIND_PHOTO, mime = "image/webp", size = 9, width = 4, height = 4, sticker = true,
        )
        var saved: Pair<AttachmentDto, AttachmentSaving.Action>? = null
        compose.setContent {
            AttachmentViewer(
                album = AttachmentAlbum(listOf(sticker), index = 0),
                streamUrl = { null },
                onShare = {},
                onSave = { attachment, action -> saved = attachment to action },
                onDismiss = {},
            )
        }

        compose.onNodeWithContentDescription("Save").assertDoesNotExist()
        compose.onNodeWithContentDescription("Save to…").performClick()
        assertThat(saved).isEqualTo(sticker to AttachmentSaving.Action.SAVE_TO)
        compose.onNodeWithText("Save to gallery").assertDoesNotExist()
    }

    @Test
    fun closeDismisses() {
        var dismissed = false
        compose.setContent {
            AttachmentViewer(
                album = AttachmentAlbum(three, index = 1),
                streamUrl = { null },
                onShare = {},
                onSave = { _, _ -> },
                onDismiss = { dismissed = true },
            )
        }

        compose.onNodeWithContentDescription("Close").performClick()
        assertThat(dismissed).isTrue()
    }
}
