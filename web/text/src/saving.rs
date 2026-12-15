//! Saving a chat's attachments (#138; the web's part, #187): what can be
//! downloaded or shared, what a message's menu lists when it has several,
//! and what the saved file is called.
//!
//! ONE rule on every client (docs/attachment-saving-2026-12-15.md; iOS
//! `AttachmentSaving`, Android `AttachmentSaving`, Windows `AttachmentFiles`,
//! Linux `attachment_files`), with the same vectors in each port's tests:
//!
//! - every attachment that is a FILE can be saved — a photo, a video, a GIF,
//!   a sticker, a voice note or other audio, a video message, a document. A
//!   location is not a file: everything it has is on the attachment, and
//!   asking the server for its bytes is a 400, so it gets nothing here;
//! - a file keeps its own name, cleaned ([`safe_file_name`]); anything else
//!   is `<kind> yyyy-MM-dd HH.mm.ss[ (n)].<ext>` — its kind's word in the
//!   reader's language, when the message was sent in the reader's zone, and
//!   from the second of a kind on, its place among them.
//!
//! Pure, so it is tested natively (`cargo test` here) rather than in a
//! browser; the web client turns its attachments into [`Facts`] and asks.

use crate::i18n::t;
use crate::media;

/// What the rule needs to know of one attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts<'a> {
    pub id: i64,
    /// "photo" | "video" | "audio" | "file" | "location".
    pub kind: &'a str,
    pub mime: Option<&'a str>,
    pub name: Option<&'a str>,
    pub sticker: bool,
    /// A video message.
    pub round: bool,
    /// A GIF: a video drawn as a picture that moves.
    pub animation: bool,
}

/// One attachment as a menu lists it when a message has several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: i64,
    pub label: String,
}

/// What a message's menu, or the viewer, offers for its attachments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offers {
    /// "Download": one item for one, a list of them for several.
    pub download: Vec<Choice>,
    /// "Share…": the first attachment with a file, where the browser can
    /// share files (`navigator.canShare({files})`) — None where it cannot.
    pub share: Option<i64>,
}

/// Whether there are bytes to save: everything but a location.
pub fn has_file(kind: &str) -> bool {
    kind != "location"
}

/// Whether the attachment came with a name of its own — a file. An empty one
/// is no name.
pub fn has_own_name(name: Option<&str>) -> bool {
    name.is_some_and(|name| !name.is_empty())
}

/// What `attachments` offer: Download for each with a file, and Share… for
/// the first of them where the browser can share files.
pub fn offers(attachments: &[Facts<'_>], can_share_files: bool) -> Offers {
    Offers {
        download: choices(attachments),
        share: can_share_files
            .then(|| attachments.iter().find(|a| has_file(a.kind)).map(|a| a.id))
            .flatten(),
    }
}

/// The attachments with a file, labelled for a list: a file by its own name,
/// anything else by its kind, numbered when the kind repeats ("Photo 1",
/// "Photo 2"). The number follows the word with a plain space, which reads
/// in every language the app speaks without a sentence of its own.
pub fn choices(attachments: &[Facts<'_>]) -> Vec<Choice> {
    let targets: Vec<&Facts<'_>> = attachments.iter().filter(|a| has_file(a.kind)).collect();
    let count = |kind: &str| {
        targets
            .iter()
            .filter(|other| !has_own_name(other.name) && kind_word(other) == kind)
            .count()
    };
    let mut seen: Vec<&str> = Vec::new();
    targets
        .iter()
        .map(|target| {
            let label = match target.name.filter(|_| has_own_name(target.name)) {
                Some(name) => name.to_string(),
                None => {
                    let kind = kind_word(target);
                    seen.push(kind);
                    if count(kind) > 1 {
                        let place = seen.iter().filter(|word| **word == kind).count();
                        format!("{kind} {place}")
                    } else {
                        kind.to_string()
                    }
                }
            };
            Choice {
                id: target.id,
                label,
            }
        })
        .collect()
}

/// The kind's own word, from the catalogue every client shares.
pub fn kind_word(attachment: &Facts<'_>) -> &'static str {
    let video = attachment.kind == "video";
    if attachment.sticker {
        t("Sticker")
    } else if video && attachment.round {
        t("Video message")
    } else if video && attachment.animation {
        t("GIF")
    } else if video {
        t("Video")
    } else if attachment.kind == "audio" {
        t("Audio")
    } else {
        t("Photo")
    }
}

/// What `attachment` is saved as. `siblings` is everything it was sent with —
/// the message's attachments, or the viewer's album of its photos and
/// videos: counted per kind, the two count the same. `sent_at_ms` is when
/// the message was sent; `offset_minutes`, the reader's zone's offset from
/// UTC at that moment, east positive.
pub fn save_name(
    attachment: &Facts<'_>,
    siblings: &[Facts<'_>],
    sent_at_ms: i64,
    offset_minutes: i64,
) -> String {
    if let Some(name) = attachment.name.filter(|_| has_own_name(attachment.name)) {
        return safe_file_name(name);
    }
    let kind = kind_word(attachment);
    let position = siblings
        .iter()
        .filter(|other| !has_own_name(other.name) && kind_word(other) == kind)
        .position(|other| other.id == attachment.id)
        .map_or(1, |index| index + 1);
    let suffix = if position > 1 {
        format!(" ({position})")
    } else {
        String::new()
    };
    safe_file_name(&format!(
        "{kind} {}{suffix}.{}",
        timestamp(sent_at_ms, offset_minutes),
        extension(attachment)
    ))
}

/// `yyyy-MM-dd HH.mm.ss`, `offset_minutes` east of UTC: Gregorian, ASCII
/// digits, and DOTS — `:` is not allowed in a Windows file name, and the
/// Finder shows it as a slash.
pub fn timestamp(milliseconds: i64, offset_minutes: i64) -> String {
    let local = milliseconds.div_euclid(1000) + offset_minutes * 60;
    let (year, month, day) = crate::paid::civil_from_days(local.div_euclid(86_400));
    let second = local.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}.{:02}.{:02}",
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

/// The extension for an attachment's type: every type the server accepts
/// (`server/src/models.rs`, `ACCEPTED`), so nothing is saved as something
/// else; for a type it does not, the kind's usual one.
pub fn extension(attachment: &Facts<'_>) -> &'static str {
    known_extension(attachment.mime).unwrap_or(match attachment.kind {
        "video" => "mp4",
        "audio" => "m4a",
        _ => "jpg",
    })
}

/// The extension for one of the twelve types the server accepts.
pub fn known_extension(mime: Option<&str>) -> Option<&'static str> {
    Some(match media::essence(mime?).as_str() {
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

/// Win32's device names: CON, PRN, AUX, NUL, COM1-9 and LPT1-9 name a DEVICE
/// in every directory and with any extension.
const RESERVED_STEMS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A file name safe to save under: never a path, never a character Windows
/// refuses, never one of Win32's device names — Linux's `safe_file_name` and
/// Windows' `SafeFileName`, the same vectors. The name is the sender's and
/// the server only checks its length; a browser cleans a download's name
/// too, each in its own way, so this is what makes the name the same in
/// every one of them.
pub fn safe_file_name(name: &str) -> String {
    let unified = name.replace('\\', "/");
    let bare = unified.rsplit('/').next().unwrap_or_default();
    let replaced: String = bare
        .chars()
        .map(|c| {
            if c < ' ' || matches!(c, '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\' | '/') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = replaced.trim().trim_end_matches('.');
    if cleaned.is_empty() {
        return "attachment.bin".to_string();
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{use_lang, Lang};

    fn with<'a>(id: i64, kind: &'a str, mime: &'a str) -> Facts<'a> {
        Facts {
            id,
            kind,
            mime: Some(mime),
            ..Facts::default()
        }
    }
    fn photo() -> Facts<'static> {
        with(1, "photo", "image/jpeg")
    }
    fn video() -> Facts<'static> {
        with(2, "video", "video/mp4")
    }
    fn gif() -> Facts<'static> {
        Facts {
            animation: true,
            ..with(3, "video", "video/mp4")
        }
    }
    fn sticker() -> Facts<'static> {
        Facts {
            sticker: true,
            ..with(4, "photo", "image/webp")
        }
    }
    fn round() -> Facts<'static> {
        Facts {
            round: true,
            ..with(5, "video", "video/mp4")
        }
    }
    fn audio() -> Facts<'static> {
        with(6, "audio", "audio/mp4")
    }
    fn file() -> Facts<'static> {
        Facts {
            name: Some("Invoice 2026.pdf"),
            ..with(7, "file", "application/pdf")
        }
    }
    fn place() -> Facts<'static> {
        with(8, "location", "application/json")
    }

    /// 2026-12-15 08:00:12 UTC.
    const SENT: i64 = 1_797_321_612_000;

    fn name(attachment: &Facts<'_>, all: &[Facts<'_>]) -> String {
        use_lang(Lang::En);
        save_name(attachment, all, SENT, 0)
    }

    fn alone(attachment: &Facts<'_>) -> String {
        name(attachment, std::slice::from_ref(attachment))
    }

    fn labels(offers: &Offers) -> Vec<&str> {
        offers.download.iter().map(|c| c.label.as_str()).collect()
    }

    // ---- what is offered ------------------------------------------------

    #[test]
    fn every_kind_with_a_file_offers_download_and_share() {
        use_lang(Lang::En);
        for attachment in [photo(), video(), gif(), sticker(), round(), audio(), file()] {
            let offered = offers(&[attachment], true);
            assert_eq!(offered.download.len(), 1, "{}", attachment.kind);
            assert_eq!(offered.share, Some(attachment.id), "{}", attachment.kind);
        }
    }

    #[test]
    fn a_location_offers_nothing() {
        assert_eq!(offers(&[place()], true), Offers::default());
        // Beside a photo, the photo's.
        let offered = offers(&[place(), photo()], true);
        assert_eq!(offered.share, Some(1));
        assert_eq!(offered.download.len(), 1);
    }

    #[test]
    fn share_only_where_the_browser_can_share_files() {
        let offered = offers(&[photo()], false);
        assert_eq!(offered.share, None);
        assert_eq!(offered.download.len(), 1);
    }

    #[test]
    fn several_attachments_are_listed_by_name_or_numbered_kind() {
        use_lang(Lang::En);
        let second = Facts { id: 10, ..photo() };
        let offered = offers(&[place(), photo(), second, file(), video()], true);
        assert_eq!(
            labels(&offered),
            ["Photo 1", "Photo 2", "Invoice 2026.pdf", "Video"]
        );
        assert_eq!(
            offered.download.iter().map(|c| c.id).collect::<Vec<_>>(),
            [1, 10, 7, 2]
        );
        // The first with a file is the one shared.
        assert_eq!(offered.share, Some(1));
    }

    #[test]
    fn the_kind_words_are_the_readers() {
        use_lang(Lang::De);
        let german = kind_word(&photo());
        use_lang(Lang::En);
        assert_ne!(german, "Photo", "the catalogue's German for Photo");
        assert_eq!(kind_word(&photo()), "Photo");
    }

    // ---- the name ---------------------------------------------------------

    #[test]
    fn a_nameless_attachment_is_named_by_its_kind_and_when_it_was_sent() {
        assert_eq!(alone(&photo()), "Photo 2026-12-15 08.00.12.jpg");
        assert_eq!(alone(&video()), "Video 2026-12-15 08.00.12.mp4");
        assert_eq!(alone(&gif()), "GIF 2026-12-15 08.00.12.mp4");
        assert_eq!(alone(&sticker()), "Sticker 2026-12-15 08.00.12.webp");
        assert_eq!(alone(&round()), "Video message 2026-12-15 08.00.12.mp4");
        assert_eq!(alone(&audio()), "Audio 2026-12-15 08.00.12.m4a");
    }

    #[test]
    fn a_file_keeps_its_own_name_cleaned() {
        assert_eq!(alone(&file()), "Invoice 2026.pdf");
        let colon = Facts {
            name: Some("a:b.pdf"),
            ..file()
        };
        assert_eq!(alone(&colon), "a_b.pdf");
        let path = Facts {
            name: Some("../../etc/passwd"),
            ..file()
        };
        assert_eq!(alone(&path), "passwd");
        let device = Facts {
            name: Some("CON.txt"),
            ..file()
        };
        assert_eq!(alone(&device), "_CON.txt");
        let dots = Facts {
            name: Some("  notes.txt..  "),
            ..file()
        };
        assert_eq!(alone(&dots), "notes.txt");
        // An empty name is no name: named by its kind.
        let empty = Facts {
            name: Some(""),
            ..photo()
        };
        assert_eq!(alone(&empty), "Photo 2026-12-15 08.00.12.jpg");
        assert_eq!(safe_file_name("..."), "attachment.bin");
    }

    #[test]
    fn the_second_and_later_of_a_kind_are_numbered_per_kind() {
        let second = Facts { id: 10, ..photo() };
        let third = Facts { id: 11, ..photo() };
        let message = [photo(), video(), second, file(), third];
        assert_eq!(name(&photo(), &message), "Photo 2026-12-15 08.00.12.jpg");
        assert_eq!(name(&second, &message), "Photo 2026-12-15 08.00.12 (2).jpg");
        assert_eq!(name(&third, &message), "Photo 2026-12-15 08.00.12 (3).jpg");
        // A photo and a video sent together are each the first of their kind.
        assert_eq!(name(&video(), &message), "Video 2026-12-15 08.00.12.mp4");
    }

    #[test]
    fn the_time_is_the_zones_padded_and_dotted() {
        assert_eq!(timestamp(SENT, 9 * 60), "2026-12-15 17.00.12");
        let early = 1_767_323_045_000; // 2026-01-02 03:04:05 UTC
        assert_eq!(timestamp(early, 0), "2026-01-02 03.04.05");
        // West of Greenwich, the evening before; half-hour zones too.
        assert_eq!(timestamp(early, -5 * 60), "2026-01-01 22.04.05");
        assert_eq!(timestamp(early, 5 * 60 + 30), "2026-01-02 08.34.05");
        // Before 1970, and a leap day.
        assert_eq!(timestamp(-1_000, 0), "1969-12-31 23.59.59");
        assert_eq!(timestamp(1_709_164_800_000, 0), "2024-02-29 00.00.00");
    }

    #[test]
    fn every_type_the_server_accepts_gets_its_own_extension() {
        let accepted = [
            ("image/jpeg", "photo", "jpg"),
            ("image/png", "photo", "png"),
            ("image/heic", "photo", "heic"),
            ("image/heif", "photo", "heif"),
            ("image/webp", "photo", "webp"),
            ("video/mp4", "video", "mp4"),
            ("video/quicktime", "video", "mov"),
            ("audio/mp4", "audio", "m4a"),
            ("audio/m4a", "audio", "m4a"),
            ("audio/mpeg", "audio", "mp3"),
            ("audio/wav", "audio", "wav"),
            ("audio/ogg", "audio", "ogg"),
        ];
        assert_eq!(accepted.len(), 12);
        for (mime, kind, expected) in accepted {
            assert_eq!(extension(&with(1, kind, mime)), expected, "{mime}");
        }
        // A parameter and a capital letter change nothing; a type the server
        // does not take is the kind's usual one.
        assert_eq!(
            extension(&with(1, "audio", "Audio/MP4; codecs=mp4a.40.2")),
            "m4a"
        );
        assert_eq!(extension(&with(1, "video", "video/x-unknown")), "mp4");
        assert_eq!(
            extension(&Facts {
                id: 1,
                kind: "photo",
                ..Facts::default()
            }),
            "jpg"
        );
    }
}
