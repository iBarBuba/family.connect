/*
 * AddToFamilyFactsMenuTest.kt
 * Family Connect (Android)
 *
 * "Add to family facts" in the REAL long-press popup (#168; docs/protocol.md,
 * "The family's own assistant"): drawn when the chat hands the popup an
 * action, right after Copy as iOS, the Mac and the web place it, and run on
 * a tap; absent when the chat hands none. The popup passes the action
 * through to the menu itself, so a test of the menu alone would not see a
 * pass-through that was forgotten.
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
import me.nettrash.familyconnect.data.db.MessageEntity
import me.nettrash.familyconnect.data.db.MessageStatus
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "en")
class AddToFamilyFactsMenuTest {

    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val words = ChatListItem.MessageItem(
        entity = MessageEntity(
            clientMsgId = "m1",
            serverId = 500,
            chatId = 3,
            senderId = 8,
            body = "Mia is allergic to peanuts.",
            createdAt = 1_700_000_000_000,
            status = MessageStatus.SENT,
        ),
        showSenderName = false,
        senderName = null,
        showTimestamp = false,
    )

    private fun showPopup(onAddFact: (() -> Unit)?) {
        compose.setContent {
            CompositionLocalProvider(LocalPlaybackCoordinator provides PlaybackCoordinator()) {
                ReactionPickerPopup(
                    target = ReactionPickerTarget(words, Rect(40f, 400f, 300f, 480f)),
                    transcripts = null,
                    myUserId = 7,
                    reactionExtras = emptyList(),
                    onPick = {},
                    onMore = {},
                    onReply = {},
                    onEdit = {},
                    onClosePoll = {},
                    onCopy = {},
                    onShare = {},
                    onAttachmentAction = { _, _ -> },
                    onReport = {},
                    onToggleBlock = {},
                    blockedUserIds = emptySet(),
                    assistantUserId = null,
                    isAiChat = false,
                    onDismiss = {},
                    chatKind = "family",
                    onAddFact = onAddFact,
                )
            }
        }
        compose.waitForIdle()
    }

    private fun rowsInOrder(vararg labels: String): List<String> = labels
        .mapNotNull { label ->
            compose.onAllNodesWithText(label, useUnmergedTree = true).fetchSemanticsNodes().firstOrNull()
                ?.let { label to it.boundsInRoot.top }
        }
        .sortedBy { it.second }
        .map { it.first }

    @Test
    fun theItemFollowsCopyAndRunsOnATap() {
        var added = 0
        showPopup(onAddFact = { added += 1 })

        assertThat(rowsInOrder("Copy", "Add to family facts", "Share"))
            .containsExactly("Copy", "Add to family facts", "Share")
            .inOrder()

        compose.onNodeWithText("Add to family facts").performClick()
        compose.waitForIdle()
        assertThat(added).isEqualTo(1)
    }

    @Test
    fun withNoActionThereIsNoItem() {
        showPopup(onAddFact = null)
        compose.onNodeWithText("Copy").assertExists()
        compose.onNodeWithText("Add to family facts").assertDoesNotExist()
    }
}
