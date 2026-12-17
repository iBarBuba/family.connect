/*
 * AttachmentSavingTest.kt
 * Family Connect (Android)
 *
 * #138's rule, which every client keeps the same: what each kind of
 * attachment may be saved, shared and opened with — a location none of
 * them — and what a saved copy is called. iOS pins the same cases in
 * AttachmentSavingTests.swift.
 */

package me.nettrash.familyconnect.util

import com.google.common.truth.Truth.assertThat
import com.google.common.truth.Truth.assertWithMessage
import me.nettrash.familyconnect.R
import me.nettrash.familyconnect.data.net.dto.AttachmentDto
import me.nettrash.familyconnect.util.AttachmentSaving.Action
import org.junit.Test
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import java.util.Locale

class AttachmentSavingTest {

    private val photo = AttachmentDto(id = 1, kind = AttachmentDto.KIND_PHOTO, mime = "image/jpeg", size = 9)
    private val photo2 = photo.copy(id = 2)
    private val photo3 = photo.copy(id = 3)
    private val video = AttachmentDto(id = 4, kind = AttachmentDto.KIND_VIDEO, mime = "video/mp4", size = 9)
    private val gif = video.copy(id = 5, animation = true)
    private val sticker = photo.copy(id = 6, mime = "image/webp", sticker = true)
    private val round = video.copy(id = 7, round = true)
    private val audio = AttachmentDto(id = 8, kind = AttachmentDto.KIND_AUDIO, mime = "audio/mp4", size = 9)
    private val file = AttachmentDto(id = 9, kind = AttachmentDto.KIND_FILE, mime = "application/pdf", size = 9, name = "Invoice.pdf")
    private val location = AttachmentDto(id = 10, kind = AttachmentDto.KIND_LOCATION, mime = "", size = 0)

    /** The kind words, in English, as the string catalogue has them. */
    private val word: (AttachmentDto) -> String = {
        when (AttachmentSaving.kindWord(it)) {
            R.string.s_sticker -> "Sticker"
            R.string.s_video_message -> "Video message"
            R.string.s_gif -> "GIF"
            R.string.s_video -> "Video"
            R.string.s_audio -> "Audio"
            else -> "Photo"
        }
    }

    private val sent = Instant.parse("2026-12-15T08:00:12Z").toEpochMilli()

    private fun name(attachment: AttachmentDto, all: List<AttachmentDto> = listOf(attachment), zone: ZoneId = ZoneOffset.UTC) =
        AttachmentSaving.fileName(attachment, all, sent, zone, word)

    // ---- What each kind gets ----

    @Test
    fun theGalleryTakesPhotosVideosAndGifsOnly() {
        assertThat(listOf(photo, video, gif).map(AttachmentSaving::offersGallery)).containsExactly(true, true, true)
        // A sticker and a video message go through Save to… instead.
        assertThat(listOf(sticker, round, audio, file, location).map(AttachmentSaving::offersGallery))
            .containsExactly(false, false, false, false, false)
    }

    @Test
    fun everyKindWithAFileSavesToAFolder_aLocationNothing() {
        val all = listOf(photo, video, gif, sticker, round, audio, file, location)
        assertThat(AttachmentSaving.targets(all, Action.SAVE_TO))
            .containsExactly(photo, video, gif, sticker, round, audio, file).inOrder()
        assertThat(AttachmentSaving.targets(all, Action.GALLERY)).containsExactly(photo, video, gif).inOrder()
        assertThat(AttachmentSaving.targets(all, Action.OPEN_WITH)).containsExactly(file)
        Action.entries.forEach { action ->
            assertThat(AttachmentSaving.targets(listOf(location), action)).isEmpty()
        }
    }

    @Test
    fun shareHandsOverTheFirstFile_neverALocation() {
        assertThat(AttachmentSaving.shareTarget(listOf(location, photo, file))).isEqualTo(photo)
        assertThat(AttachmentSaving.shareTarget(listOf(location))).isNull()
        assertThat(AttachmentSaving.shareTarget(emptyList())).isNull()
    }

    @Test
    fun choicesNameFilesAndNumberRepeatedKinds() {
        val all = listOf(photo, location, photo2, file, video)
        assertThat(AttachmentSaving.choices(all, Action.SAVE_TO, word).map { it.label })
            .containsExactly("Photo 1", "Photo 2", "Invoice.pdf", "Video").inOrder()
        assertThat(AttachmentSaving.choices(all, Action.GALLERY, word).map { it.attachment })
            .containsExactly(photo, photo2, video).inOrder()
        assertThat(AttachmentSaving.choices(all, Action.OPEN_WITH, word).map { it.label }).containsExactly("Invoice.pdf")
        // One of a kind is not numbered.
        assertThat(AttachmentSaving.choices(listOf(photo, video), Action.SAVE_TO, word).map { it.label })
            .containsExactly("Photo", "Video").inOrder()
    }

    @Test
    fun everyOutcomeSaysSomething() {
        val messages = AttachmentSaving.Outcome.entries.map(AttachmentSaving::message)
        assertThat(messages).containsNoDuplicates()
        assertThat(AttachmentSaving.message(AttachmentSaving.Outcome.SAVED_TO_GALLERY)).isEqualTo(R.string.s_saved_to_gallery)
        assertThat(AttachmentSaving.message(AttachmentSaving.Outcome.NEEDS_PERMISSION)).isEqualTo(R.string.e_gallery_permission)
    }

    // ---- The name ----

    @Test
    fun anUnnamedAttachmentIsNamedByItsKindAndWhenItWasSent() {
        assertThat(name(photo)).isEqualTo("Photo 2026-12-15 08.00.12.jpg")
        assertThat(name(video)).isEqualTo("Video 2026-12-15 08.00.12.mp4")
        assertThat(name(gif)).isEqualTo("GIF 2026-12-15 08.00.12.mp4")
        assertThat(name(sticker)).isEqualTo("Sticker 2026-12-15 08.00.12.webp")
        assertThat(name(round)).isEqualTo("Video message 2026-12-15 08.00.12.mp4")
        assertThat(name(audio)).isEqualTo("Audio 2026-12-15 08.00.12.m4a")
    }

    @Test
    fun theTimeIsTheDevicesZone_zeroPadded_asciiDigits() {
        assertThat(name(photo, zone = ZoneId.of("Asia/Tokyo"))).isEqualTo("Photo 2026-12-15 17.00.12.jpg")
        val newYear = Instant.parse("2026-12-31T23:59:59Z").toEpochMilli()
        assertThat(AttachmentSaving.timestamp(newYear, ZoneId.of("Asia/Tokyo"))).isEqualTo("2027-01-01 08.59.59")
        val early = Instant.parse("2026-01-05T03:04:05Z").toEpochMilli()
        val before = Locale.getDefault()
        try {
            // Whatever digits the reader's language writes, a file name is
            // read by other software too.
            Locale.setDefault(Locale.forLanguageTag("ar-EG"))
            assertThat(AttachmentSaving.timestamp(early, ZoneOffset.UTC)).isEqualTo("2026-01-05 03.04.05")
        } finally {
            Locale.setDefault(before)
        }
    }

    @Test
    fun theSecondOfAKindIsNumbered_perKind() {
        val all = listOf(photo, video, photo2, file, photo3)
        assertThat(name(photo, all)).isEqualTo("Photo 2026-12-15 08.00.12.jpg")
        assertThat(name(photo2, all)).isEqualTo("Photo 2026-12-15 08.00.12 (2).jpg")
        assertThat(name(photo3, all)).isEqualTo("Photo 2026-12-15 08.00.12 (3).jpg")
        // The only video, so no number, however many photos there are.
        assertThat(name(video, all)).isEqualTo("Video 2026-12-15 08.00.12.mp4")
    }

    @Test
    fun aFileKeepsItsOwnName_cleaned() {
        assertThat(name(file)).isEqualTo("Invoice.pdf")
        assertThat(name(file.copy(name = "../etc/passwd"))).isEqualTo("_etc_passwd")
        assertThat(name(file.copy(name = "  .hidden "))).isEqualTo("hidden")
        assertThat(name(file.copy(name = "a:b\\c.txt"))).isEqualTo("a_b_c.txt")
        assertThat(name(file.copy(name = "...."))).isEqualTo("file")
        assertThat(name(file.copy(name = "x".repeat(300))).length).isEqualTo(255)
        // An empty name is no name.
        assertThat(name(photo.copy(name = ""))).isEqualTo("Photo 2026-12-15 08.00.12.jpg")
    }

    @Test
    fun everyTypeTheServerAcceptsKeepsItsExtension() {
        val expected = mapOf(
            "image/jpeg" to "jpg", "image/png" to "png", "image/heic" to "heic", "image/heif" to "heif",
            "image/webp" to "webp", "video/mp4" to "mp4", "video/quicktime" to "mov",
            "audio/mp4" to "m4a", "audio/m4a" to "m4a", "audio/x-m4a" to "m4a", "audio/mpeg" to "mp3",
            "audio/ogg" to "ogg", "audio/aac" to "aac", "audio/wav" to "wav", "audio/x-wav" to "wav",
            "IMAGE/PNG" to "png",
        )
        expected.forEach { (mime, ext) ->
            val kind = when {
                mime.startsWith("video", ignoreCase = true) -> AttachmentDto.KIND_VIDEO
                mime.startsWith("audio") -> AttachmentDto.KIND_AUDIO
                else -> AttachmentDto.KIND_PHOTO
            }
            val attachment = AttachmentDto(id = 1, kind = kind, mime = mime, size = 9)
            assertWithMessage(mime).that(AttachmentSaving.fileExtension(attachment)).isEqualTo(ext)
        }
        // Something it did not say: what the kind most likely is.
        assertThat(AttachmentSaving.fileExtension(video.copy(mime = ""))).isEqualTo("mp4")
        assertThat(AttachmentSaving.fileExtension(audio.copy(mime = ""))).isEqualTo("m4a")
        assertThat(AttachmentSaving.fileExtension(photo.copy(mime = ""))).isEqualTo("jpg")
    }

    @Test
    fun theCacheNameReadsTheSameTable() {
        assertThat(photo.copy(id = 34, mime = "image/heif").fallbackFileName).isEqualTo("photo-34.heif")
        assertThat(sticker.copy(id = 35).fallbackFileName).isEqualTo("photo-35.webp")
        assertThat(audio.copy(id = 36, mime = "audio/m4a").fallbackFileName).isEqualTo("voice-36.m4a")
    }
}
