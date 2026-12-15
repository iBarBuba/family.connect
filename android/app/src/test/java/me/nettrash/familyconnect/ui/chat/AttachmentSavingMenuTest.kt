/*
 * AttachmentSavingMenuTest.kt
 * Family Connect (Android)
 *
 * The REAL long-press popup's save, share and open rows (#138): every
 * attachment with a file can be saved — to the gallery where it takes it,
 * through the system's save screen always — a file opened with a chosen
 * app, and a location offers none of it. With several attachments the row
 * opens a page that lists them, so the one acted on is the one picked, not
 * whichever came first.
 *
 * Composed as the chat composes it, with the app-wide playback owner
 * provided (as MainActivity does) — the popup reads it for a voice note's
 * speed.
 */

package me.nettrash.familyconnect.ui.chat

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.google.common.truth.Truth.assertThat
import com.google.common.truth.Truth.assertWithMessage
import me.nettrash.familyconnect.data.db.MessageEntity
import me.nettrash.familyconnect.data.db.MessageStatus
import me.nettrash.familyconnect.data.net.dto.AttachmentDto
import me.nettrash.familyconnect.data.net.dto.AttachmentsCodec
import me.nettrash.familyconnect.util.AttachmentSaving.Action
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "en")
class AttachmentSavingMenuTest {

    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val photo = AttachmentDto(id = 1, kind = AttachmentDto.KIND_PHOTO, mime = "image/jpeg", size = 9, width = 4, height = 3)
    private val photo2 = photo.copy(id = 2)
    private val sticker = photo.copy(id = 3, mime = "image/webp", sticker = true)
    private val file = AttachmentDto(id = 4, kind = AttachmentDto.KIND_FILE, mime = "application/pdf", size = 9, name = "Invoice.pdf")
    private val location = AttachmentDto(
        id = 5, kind = AttachmentDto.KIND_LOCATION, mime = "", size = 0, latitude = 51.5, longitude = -0.12,
    )

    private val acted = mutableListOf<Pair<AttachmentDto, Action>>()
    private var shared = 0

    private fun show(attachments: List<AttachmentDto>, body: String = "") {
        val item = ChatListItem.MessageItem(
            entity = MessageEntity(
                clientMsgId = "m1",
                serverId = 500,
                chatId = 3,
                senderId = ME,
                body = body,
                createdAt = 1_700_000_000_000,
                status = MessageStatus.SENT,
                attachmentsJson = AttachmentsCodec.encode(attachments),
            ),
            showSenderName = false,
            senderName = null,
            showTimestamp = false,
        )
        compose.setContent {
            CompositionLocalProvider(LocalPlaybackCoordinator provides PlaybackCoordinator()) {
                ReactionPickerPopup(
                    target = ReactionPickerTarget(item, Rect(40f, 400f, 300f, 480f)),
                    transcripts = null,
                    myUserId = ME,
                    reactionExtras = emptyList(),
                    onPick = {},
                    onMore = {},
                    onReply = {},
                    onEdit = {},
                    onClosePoll = {},
                    onCopy = {},
                    onShare = { shared++ },
                    onAttachmentAction = { attachment, action -> acted += attachment to action },
                    onReport = {},
                    onToggleBlock = {},
                    blockedUserIds = emptySet(),
                    assistantUserId = null,
                    isAiChat = false,
                    onDismiss = {},
                    chatKind = "direct",
                )
            }
        }
        compose.waitForIdle()
    }

    private fun drawn(label: String) =
        compose.onAllNodesWithText(label, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty()

    @Test
    fun aPhotoGoesToTheGalleryOrAFolder_andShares() {
        show(listOf(photo))
        assertThat(drawn("Save to gallery")).isTrue()
        assertThat(drawn("Save to…")).isTrue()
        assertThat(drawn("Open with…")).isFalse()
        assertThat(drawn("Share")).isTrue()

        compose.onNodeWithText("Save to…").performClick()
        compose.waitForIdle()
        // One attachment: acted on straight away, no page to pick from.
        assertThat(acted).containsExactly(photo to Action.SAVE_TO)
    }

    @Test
    fun aFileSavesToAFolderAndOpensWithAChosenApp() {
        show(listOf(file))
        assertThat(drawn("Save to gallery")).isFalse()
        assertThat(drawn("Save to…")).isTrue()
        assertThat(drawn("Share")).isTrue()

        compose.onNodeWithText("Open with…").performClick()
        compose.waitForIdle()
        assertThat(acted).containsExactly(file to Action.OPEN_WITH)
    }

    @Test
    fun aStickerIsNotForTheGallery() {
        show(listOf(sticker))
        assertThat(drawn("Save to gallery")).isFalse()
        assertThat(drawn("Save to…")).isTrue()
    }

    @Test
    fun aLocationHasNothingToSaveOrShare() {
        show(listOf(location))
        listOf("Save to gallery", "Save to…", "Open with…", "Share").forEach { label ->
            assertWithMessage(label).that(drawn(label)).isFalse()
        }
        assertThat(drawn("Reply")).isTrue()
    }

    @Test
    fun aLocationWithWordsSharesTheWords() {
        show(listOf(location), body = "Meet here")
        assertThat(drawn("Share")).isTrue()
        assertThat(drawn("Save to…")).isFalse()
    }

    @Test
    fun severalAttachmentsAreListedToPickOne() {
        show(listOf(photo, location, photo2, file))
        compose.onNodeWithText("Save to…").performClick()
        compose.waitForIdle()
        assertThat(acted).isEmpty()
        // The page: the way back, then every attachment with a file — not the location.
        assertThat(drawn("Back")).isTrue()
        assertThat(drawn("Photo 1")).isTrue()
        assertThat(drawn("Photo 2")).isTrue()
        assertThat(drawn("Invoice.pdf")).isTrue()
        assertThat(drawn("Reply")).isFalse()

        compose.onNodeWithText("Photo 2").performClick()
        compose.waitForIdle()
        assertThat(acted).containsExactly(photo2 to Action.SAVE_TO)
    }

    @Test
    fun backReturnsToTheMenu() {
        show(listOf(photo, photo2))
        compose.onNodeWithText("Save to gallery").performClick()
        compose.waitForIdle()
        assertThat(drawn("Photo 1")).isTrue()
        assertThat(drawn("Save to…")).isFalse()

        compose.onNodeWithText("Back").performClick()
        compose.waitForIdle()
        assertThat(drawn("Reply")).isTrue()
        assertThat(drawn("Photo 1")).isFalse()
        assertThat(acted).isEmpty()
    }

    private companion object {
        const val ME = 7L
    }
}
