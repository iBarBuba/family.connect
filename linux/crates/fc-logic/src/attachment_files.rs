//! What the window asks of an attachment before it draws or saves one (`AttachmentFiles.cs`) —
//! ported from the web client's attachment view (`web/src/views/attachments.rs`), which is where
//! these rules were first written down, and tested with its vectors.

use std::collections::HashMap;

use fc_core::protocol::{AttachmentDto, MessageDto};
use fc_core::store::times;
use fc_core::text::string_catalog::StringCatalog;
use fc_text::media;
use time::OffsetDateTime;

use crate::date_culture::{TimeZone, local};

/// Which bytes a tile draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileSource {
    /// Nothing to fetch: a video with no poster is drawn as a labelled box.
    None,
    /// The small copy the uploader made.
    Preview,
    /// The photo itself, when it has no small copy.
    Original,
}

/// The preview when there is one; a PHOTO's own bytes when there is not; and for a video without a
/// poster, nothing — a tile never downloads a whole video to draw itself.
///
/// A STICKER IS ALWAYS ITS ORIGINAL, whatever `has_preview` says. A preview is a JPEG — no
/// transparency, one frame — and the flag can be true on a sticker nobody made a preview for: an
/// upload whose bytes the family already holds inherits it from the row it deduplicated against,
/// and somebody may once have sent that same PNG as a photograph (docs/protocol.md, "And it has no
/// preview").
pub fn source_for(attachment: &AttachmentDto) -> TileSource {
    if attachment.sticker {
        TileSource::Original
    } else if attachment.has_preview {
        TileSource::Preview
    } else if attachment.kind == "photo" {
        TileSource::Original
    } else {
        TileSource::None
    }
}

/// Win32's device names, which are reserved in EVERY directory and with ANY extension.
const RESERVED_STEMS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// What Windows refuses in a file name (`Path.GetInvalidFileNameChars()` on Windows): the control
/// characters, and `"<>|:*?\/`.
fn refused(character: char) -> bool {
    character < ' '
        || matches!(
            character,
            '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\' | '/'
        )
}

/// A file name safe to write: never a path, never a character Windows refuses, and never one of
/// Win32's device names.
///
/// The name comes from whoever sent the attachment, and the server does not vet it: for a file it
/// checks that the name is 1..=MAX_NAME_LEN characters after trimming and nothing else
/// (`handlers_attachment.rs`). So this is not a belt to the server's braces — it is the only guard
/// there is.
///
/// The device names are the part that is easy to miss on Windows: Win32 resolves CON, PRN, AUX,
/// NUL, COM1-9 and LPT1-9 to a DEVICE in every directory and with any extension. A leading
/// underscore is enough to make it an ordinary name again.
///
/// LINUX KEEPS WINDOWS' RULES, deliberately — a Linux file system takes everything but `/` and NUL
/// (what .NET's `GetInvalidFileNameChars` answers there), but a name saved here goes on to USB
/// sticks (FAT, exFAT, NTFS) and SMB shares, which refuse exactly these. The C#'s tests, written on
/// Windows, pin them.
pub fn safe_file_name(name: &str) -> String {
    let unified = name.replace('\\', "/");
    let bare = unified.rsplit('/').next().unwrap_or_default();
    let replaced: String = bare
        .chars()
        .map(|character| if refused(character) { '_' } else { character })
        .collect();
    // `Trim()` — .NET's white space is Rust's — then `TrimEnd('.')`, in that order.
    let cleaned = replaced.trim().trim_end_matches('.');
    if cleaned.is_empty() {
        return "attachment.bin".to_string();
    }
    // `Path.GetFileNameWithoutExtension`: everything before the last dot.
    let stem = cleaned.rfind('.').map_or(cleaned, |dot| &cleaned[..dot]);
    if RESERVED_STEMS
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(stem))
    {
        format!("_{cleaned}")
    } else {
        cleaned.to_string()
    }
}

/// What a dragged-out attachment is called: its own name, or one made from its kind and type. A
/// save names it by [`save_name`], which knows when the message was sent.
pub fn file_name(attachment: &AttachmentDto) -> String {
    if let Some(name) = attachment.name.as_deref().filter(|name| !name.is_empty()) {
        return name.to_string();
    }
    let extension = known_extension(attachment.mime.as_deref()).unwrap_or("bin");
    format!("{}-{}.{extension}", attachment.kind, attachment.id.max(0))
}

// ---- saving and opening a chat's attachments (#138, #186) ----------------------------------------
//
// ONE rule on every client (docs/attachment-saving-2026-12-15.md; `AttachmentFiles.cs`): every
// attachment that is a file can be saved, from the viewer and from the message's menu. A location
// is not a file — everything it has is on the attachment, and asking the server for its bytes is a
// 400 — so it gets no Save. Linux keeps no Share (D12).

/// One attachment of a message, as a menu lists it when there are several to pick from.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachmentChoice {
    pub attachment: AttachmentDto,
    pub label: String,
}

/// Whether there are bytes to save: everything but a location.
pub fn has_file(attachment: &AttachmentDto) -> bool {
    attachment.kind != "location"
}

/// Whether the attachment came with a name of its own — a file. An empty one is no name.
pub fn has_own_name(attachment: &AttachmentDto) -> bool {
    attachment
        .name
        .as_deref()
        .is_some_and(|name| !name.is_empty())
}

/// What "Save…" lists when a message has several: each attachment with a file — a file by its own
/// name, anything else by its kind, numbered when the kind repeats ("Photo 1", "Photo 2"). The
/// number follows the word with a plain space, which reads in every language the app speaks
/// without a sentence of its own.
pub fn choices(attachments: &[AttachmentDto], say: &dyn StringCatalog) -> Vec<AttachmentChoice> {
    listed(attachments.iter().filter(|a| has_file(a)), say)
}

/// What "Open file" lists: the message's files, by their names.
pub fn files(attachments: &[AttachmentDto], say: &dyn StringCatalog) -> Vec<AttachmentChoice> {
    listed(attachments.iter().filter(|a| a.kind == "file"), say)
}

fn listed<'a>(
    targets: impl Iterator<Item = &'a AttachmentDto>,
    say: &dyn StringCatalog,
) -> Vec<AttachmentChoice> {
    let all: Vec<&AttachmentDto> = targets.collect();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for target in all.iter().filter(|target| !has_own_name(target)) {
        *counts
            .entry(kind_word(target, say).to_string())
            .or_default() += 1;
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    all.into_iter()
        .map(|target| {
            let label = match target.name.as_deref() {
                Some(name) if has_own_name(target) => name.to_string(),
                _ => {
                    let kind = kind_word(target, say).to_string();
                    let place = seen.entry(kind.clone()).or_default();
                    *place += 1;
                    if counts.get(&kind).copied().unwrap_or(0) > 1 {
                        format!("{kind} {place}")
                    } else {
                        kind
                    }
                }
            };
            AttachmentChoice {
                attachment: target.clone(),
                label,
            }
        })
        .collect()
}

/// The kind's own word, from the catalogue every client shares.
pub fn kind_word<'a>(attachment: &AttachmentDto, say: &'a dyn StringCatalog) -> &'a str {
    let video = attachment.kind == "video";
    if attachment.sticker {
        say.get("Sticker")
    } else if video && attachment.round {
        say.get("Video message")
    } else if video && attachment.animation {
        say.get("GIF")
    } else if video {
        say.get("Video")
    } else if attachment.kind == "audio" {
        say.get("Audio")
    } else {
        say.get("Photo")
    }
}

/// What a chat's attachment is saved as (#138): a file keeps its own name, cleaned; anything else
/// is `<kind> yyyy-MM-dd HH.mm.ss[ (n)].<ext>` — its kind's word, when the message was sent
/// (`sent_at`, milliseconds since the epoch) in `zone`, and from the second of a kind on, its place
/// among them. `attachments` is everything it was sent with — the message's attachments, or the
/// viewer's album of its photos and videos: counted per kind, the two count the same.
pub fn save_name(
    attachment: &AttachmentDto,
    attachments: &[AttachmentDto],
    sent_at: i64,
    zone: &dyn TimeZone,
    say: &dyn StringCatalog,
) -> String {
    if let Some(name) = attachment
        .name
        .as_deref()
        .filter(|_| has_own_name(attachment))
    {
        return safe_file_name(name);
    }
    let kind = kind_word(attachment, say);
    let position = attachments
        .iter()
        .filter(|other| !has_own_name(other) && kind_word(other, say) == kind)
        .position(|other| other.id == attachment.id)
        .map_or(1, |index| index + 1);
    let suffix = if position > 1 {
        format!(" ({position})")
    } else {
        String::new()
    };
    safe_file_name(&format!(
        "{kind} {}{suffix}.{}",
        timestamp(sent_at, zone),
        extension(attachment)
    ))
}

/// When `message` was sent, in milliseconds since the epoch — or `None` for a stamp that is not one.
pub fn sent_at(message: &MessageDto) -> Option<i64> {
    times::instant(Some(&message.created_at))
}

/// `yyyy-MM-dd HH.mm.ss` in `zone`: Gregorian, ASCII digits, and DOTS — `:` is not allowed in a
/// Windows file name, and a name saved here goes on to USB sticks and SMB shares
/// ([`safe_file_name`]).
pub fn timestamp(milliseconds: i64, zone: &dyn TimeZone) -> String {
    let instant = OffsetDateTime::from_unix_timestamp_nanos(i128::from(milliseconds) * 1_000_000)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let wall = local(instant, zone);
    format!(
        "{:04}-{:02}-{:02} {:02}.{:02}.{:02}",
        wall.year(),
        u8::from(wall.month()),
        wall.day(),
        wall.hour(),
        wall.minute(),
        wall.second()
    )
}

/// The extension for an attachment's type: every type the server accepts (`server/src/models.rs`,
/// `ACCEPTED`), so nothing is saved as something else; for a type it does not, the kind's usual one.
pub fn extension(attachment: &AttachmentDto) -> &'static str {
    known_extension(attachment.mime.as_deref()).unwrap_or(match attachment.kind.as_str() {
        "video" => "mp4",
        "audio" => "m4a",
        _ => "jpg",
    })
}

fn known_extension(mime: Option<&str>) -> Option<&'static str> {
    let essence = media::essence(mime?);
    Some(match essence.as_str() {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/heic" => "heic",
        "image/heif" => "heif",
        "image/webp" => "webp",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "audio/mp4" | "audio/m4a" | "audio/x-m4a" => "m4a",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        "audio/aac" => "aac",
        "audio/wav" | "audio/x-wav" => "wav",
        _ => return None,
    })
}

/// A long name with its middle given up, so its start AND its extension stay readable. Counted in
/// scalars (`char`s), so a cut never splits an emoji.
pub fn middle_truncate(name: &str, room: usize) -> String {
    let scalars: Vec<char> = name.chars().collect();
    if scalars.len() <= room || room < 5 {
        return name.to_string();
    }
    let tail = (room - 1) / 3;
    let head = room - 1 - tail;
    let start: String = scalars[..head].iter().collect();
    let end: String = scalars[scalars.len() - tail..].iter().collect();
    format!("{start}…{end}")
}
