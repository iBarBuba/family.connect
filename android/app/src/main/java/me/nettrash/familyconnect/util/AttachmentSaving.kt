/*
 * AttachmentSaving.kt
 * Family Connect (Android)
 *
 * What can be saved, where to, and under what name (#138; the design is
 * docs/attachment-saving-2026-12-15.md).
 *
 * ONE rule on every client: every attachment that is a file can be saved,
 * from the viewer and from the message menu. A location is not a file —
 * everything it has is carried on the attachment itself, and asking the
 * server for its bytes is a 400 — so it gets neither Save nor Share.
 *
 * Android saves two ways: "Save to gallery" puts a photo, video or GIF in
 * the phone's own gallery (GallerySaver), and "Save to…" hands any kind to
 * the system's file picker, so the person chooses the folder.
 *
 * iOS counterpart: Models/AttachmentSaving.swift — the same rule and the
 * same name.
 */

package me.nettrash.familyconnect.util

import androidx.annotation.StringRes
import me.nettrash.familyconnect.R
import me.nettrash.familyconnect.data.net.dto.AttachmentDto
import java.time.Instant
import java.time.ZoneId
import java.util.Locale

object AttachmentSaving {

    /** What a menu row or a viewer item does with one attachment. */
    enum class Action {
        /** Into the gallery: photos, videos and GIFs. */
        GALLERY,

        /** Through the system's file picker: every kind. */
        SAVE_TO,

        /** The system's chooser of apps: files. */
        OPEN_WITH,
    }

    /** One attachment a pick page can offer, and what its row says. */
    data class Choice(val attachment: AttachmentDto, val label: String)

    /**
     * How a save ended, for a screen that says so in a toast — the thread,
     * which has no strip of its own ([message]).
     */
    enum class Outcome { SAVED_TO_GALLERY, SAVED, NOT_DOWNLOADED, NEEDS_PERMISSION, FAILED }

    /** What the person is told about [outcome]: every one says something. */
    @StringRes
    fun message(outcome: Outcome): Int = when (outcome) {
        Outcome.SAVED_TO_GALLERY -> R.string.s_saved_to_gallery
        Outcome.SAVED -> R.string.s_saved
        Outcome.NOT_DOWNLOADED -> R.string.e_download_to_save_failed
        Outcome.NEEDS_PERMISSION -> R.string.e_gallery_permission
        Outcome.FAILED -> R.string.e_save_failed
    }

    // ---- What can be saved ----

    /** Whether the attachment is a file at all. Everything but a location. */
    fun hasFile(attachment: AttachmentDto): Boolean = !attachment.isLocation

    /**
     * Whether the gallery takes it: photos, videos and GIFs (a GIF is a
     * silent MP4, so it goes in as a video). Not a sticker, which is a
     * family's picture of a different kind, and not a video message, which
     * is a recording — both go through Save to….
     */
    fun offersGallery(attachment: AttachmentDto): Boolean =
        !attachment.isSticker && !attachment.isRound &&
            (attachment.kind == AttachmentDto.KIND_PHOTO || attachment.isVideo)

    /** The attachments of a message an [action] can act on, in order. */
    fun targets(attachments: List<AttachmentDto>, action: Action): List<AttachmentDto> =
        attachments.filter {
            when (action) {
                Action.GALLERY -> offersGallery(it)
                Action.SAVE_TO -> hasFile(it)
                Action.OPEN_WITH -> it.isFile
            }
        }

    /**
     * What Share hands over: the first attachment with a file, never a
     * location (#138 — a location's Share asked the server for bytes it
     * has never had, and always failed).
     */
    fun shareTarget(attachments: List<AttachmentDto>): AttachmentDto? = attachments.firstOrNull(::hasFile)

    /**
     * The rows of a pick page — one per target, labelled so that two photos
     * can be told apart: a file by its own name, anything else by its kind,
     * numbered when there are several of that kind.
     */
    fun choices(
        attachments: List<AttachmentDto>,
        action: Action,
        word: (AttachmentDto) -> String,
    ): List<Choice> {
        val targets = targets(attachments, action)
        val counts = targets.filter { it.name.isNullOrEmpty() }.groupingBy(word).eachCount()
        val seen = mutableMapOf<String, Int>()
        return targets.map { target ->
            val name = target.name
            val label = if (!name.isNullOrEmpty()) {
                name
            } else {
                val kind = word(target)
                val number = (seen[kind] ?: 0) + 1
                seen[kind] = number
                if ((counts[kind] ?: 0) > 1) "$kind $number" else kind
            }
            Choice(target, label)
        }
    }

    // ---- The name ----

    /**
     * What the saved file is called.
     *
     * A file keeps its own name. A photo, video, GIF, sticker, video message
     * or audio has none, so it is named by its kind and when the message was
     * sent — "Photo 2026-12-15 08.00.12.jpg" — instead of "photo-34.jpg",
     * which says nothing to anybody. The second and later of the same kind
     * in one message get " (2)", " (3)".
     *
     * [attachments] is the message's whole list (or the viewer's album,
     * which holds every photo, video and GIF of it — so both count the
     * same). The time is in the device's zone, with dots: a colon is not a
     * legal character in a Windows file name.
     */
    fun fileName(
        attachment: AttachmentDto,
        attachments: List<AttachmentDto>,
        sentAtMillis: Long,
        zone: ZoneId = ZoneId.systemDefault(),
        word: (AttachmentDto) -> String,
    ): String {
        val name = attachment.name
        if (!name.isNullOrEmpty()) return safeFileName(name)
        val kind = word(attachment)
        val siblings = attachments.filter { it.name.isNullOrEmpty() && word(it) == kind }
        val position = siblings.indexOfFirst { it.id == attachment.id } + 1
        val suffix = if (position > 1) " ($position)" else ""
        return safeFileName("$kind ${timestamp(sentAtMillis, zone)}$suffix.${fileExtension(attachment)}")
    }

    /** The kind's own word, in the reader's language. */
    @StringRes
    fun kindWord(attachment: AttachmentDto): Int = when {
        attachment.isSticker -> R.string.s_sticker
        attachment.isRound -> R.string.s_video_message
        attachment.isAnimation -> R.string.s_gif
        attachment.isVideo -> R.string.s_video
        attachment.isAudio -> R.string.s_audio
        else -> R.string.s_photo
    }

    /**
     * `yyyy-MM-dd HH.mm.ss`, Gregorian and ASCII digits whatever the
     * device's own numbering is: a file name is read by other software too.
     */
    fun timestamp(millis: Long, zone: ZoneId): String {
        val time = Instant.ofEpochMilli(millis).atZone(zone)
        return String.format(
            Locale.ROOT, "%04d-%02d-%02d %02d.%02d.%02d",
            time.year, time.monthValue, time.dayOfMonth, time.hour, time.minute, time.second,
        )
    }

    /**
     * The extension for an attachment's type — every type the server
     * accepts (docs/protocol.md), so nothing it sends is saved as something
     * else. [AttachmentDto.fallbackFileName] reads the same table.
     */
    fun fileExtension(attachment: AttachmentDto): String = when (attachment.mime.lowercase(Locale.ROOT)) {
        "image/jpeg" -> "jpg"
        "image/png" -> "png"
        "image/heic" -> "heic"
        "image/heif" -> "heif"
        // A sticker saved or shared keeps its own type: the extension is
        // what tells the receiving app it may be animated.
        "image/webp" -> "webp"
        "video/mp4" -> "mp4"
        "video/quicktime" -> "mov"
        // A voice note is a sound file, named as one (#79).
        "audio/mp4", "audio/x-m4a", "audio/m4a" -> "m4a"
        "audio/mpeg" -> "mp3"
        "audio/ogg" -> "ogg"
        "audio/aac" -> "aac"
        "audio/wav", "audio/x-wav" -> "wav"
        "audio/flac" -> "flac"
        else -> when {
            attachment.isVideo -> "mp4"
            attachment.isAudio -> "m4a"
            else -> "jpg"
        }
    }

    /**
     * A filename safe to create on this device — the same cleaning
     * [me.nettrash.familyconnect.data.repo.AttachmentRepository.safeFileName]
     * gives the cache: a slash would become a path, a leading dot would hide
     * the file from every app it is handed to.
     */
    fun safeFileName(name: String): String {
        val cleaned = name
            .replace('/', '_')
            .replace('\\', '_')
            .replace(':', '_')
            .trim()
            .trimStart('.')
        return cleaned.ifEmpty { "file" }.take(255)
    }
}
