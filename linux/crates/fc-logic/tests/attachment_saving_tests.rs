//! `AttachmentSavingTests`: saving attachments (#138, the Linux part #186) — what can be saved, what
//! the menu lists when a message has several, and what the saved file is called. The rule and the
//! vectors every client shares (iOS `AttachmentSavingTests`, Android `AttachmentSavingTest`,
//! Windows `AttachmentSavingTests`).

use fc_core::protocol::{AttachmentDto, MessageDto};
use fc_core::text::string_catalog::EnglishCatalog;
use fc_logic::attachment_files;
use time::UtcOffset;

fn with(id: i64, kind: &str, mime: &str) -> AttachmentDto {
    AttachmentDto {
        mime: Some(mime.to_string()),
        ..AttachmentDto::new(id, kind)
    }
}

fn photo() -> AttachmentDto {
    with(1, "photo", "image/jpeg")
}
fn video() -> AttachmentDto {
    with(2, "video", "video/mp4")
}
fn gif() -> AttachmentDto {
    AttachmentDto {
        animation: true,
        ..with(3, "video", "video/mp4")
    }
}
fn sticker() -> AttachmentDto {
    AttachmentDto {
        sticker: true,
        ..with(4, "photo", "image/webp")
    }
}
fn round() -> AttachmentDto {
    AttachmentDto {
        round: true,
        ..with(5, "video", "video/mp4")
    }
}
fn audio() -> AttachmentDto {
    with(6, "audio", "audio/mp4")
}
fn file() -> AttachmentDto {
    AttachmentDto {
        name: Some("Invoice 2026.pdf".to_string()),
        ..with(7, "file", "application/pdf")
    }
}
fn place() -> AttachmentDto {
    AttachmentDto {
        latitude: Some(51.5),
        longitude: Some(-0.1),
        ..with(8, "location", "application/json")
    }
}

/// 2026-12-15 08:00:12 UTC.
const SENT: i64 = 1_797_321_612_000;

fn name(attachment: &AttachmentDto, all: &[AttachmentDto]) -> String {
    let say = EnglishCatalog::new();
    attachment_files::save_name(attachment, all, SENT, &UtcOffset::UTC, &say)
}

fn alone(attachment: &AttachmentDto) -> String {
    name(attachment, std::slice::from_ref(attachment))
}

// ---- what can be saved ------------------------------------------------------------------------

#[test]
fn every_kind_with_a_file_can_be_saved_but_a_location_cannot() {
    for attachment in [photo(), video(), gif(), sticker(), round(), audio(), file()] {
        assert!(
            attachment_files::has_file(&attachment),
            "{}",
            attachment.kind
        );
    }
    assert!(!attachment_files::has_file(&place()));
}

#[test]
fn several_attachments_are_listed_by_name_or_numbered_kind() {
    let say = EnglishCatalog::new();
    let second = AttachmentDto { id: 10, ..photo() };
    let labels: Vec<String> =
        attachment_files::choices(&[place(), photo(), second, file(), video()], &say)
            .into_iter()
            .map(|choice| choice.label)
            .collect();
    assert_eq!(labels, ["Photo 1", "Photo 2", "Invoice 2026.pdf", "Video"]);
    // Open file lists the files only.
    let other = AttachmentDto {
        id: 11,
        name: Some("b.pdf".to_string()),
        ..file()
    };
    let files: Vec<String> = attachment_files::files(&[photo(), file(), other], &say)
        .into_iter()
        .map(|choice| choice.label)
        .collect();
    assert_eq!(files, ["Invoice 2026.pdf", "b.pdf"]);
}

// ---- the name ---------------------------------------------------------------------------------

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
    // Linux keeps Windows' rules: the name goes on to USB sticks and SMB shares.
    let colon = AttachmentDto {
        name: Some("a:b.pdf".to_string()),
        ..file()
    };
    assert_eq!(alone(&colon), "a_b.pdf");
    let path = AttachmentDto {
        name: Some("../../etc/passwd".to_string()),
        ..file()
    };
    assert_eq!(alone(&path), "passwd");
    // An empty name is no name: named, and numbered, by its kind.
    let empty = AttachmentDto {
        name: Some(String::new()),
        ..photo()
    };
    assert_eq!(alone(&empty), "Photo 2026-12-15 08.00.12.jpg");
}

#[test]
fn the_second_and_later_of_a_kind_are_numbered_per_kind() {
    let second = AttachmentDto { id: 10, ..photo() };
    let third = AttachmentDto { id: 11, ..photo() };
    let message = [photo(), video(), second.clone(), file(), third.clone()];
    assert_eq!(name(&photo(), &message), "Photo 2026-12-15 08.00.12.jpg");
    assert_eq!(name(&second, &message), "Photo 2026-12-15 08.00.12 (2).jpg");
    assert_eq!(name(&third, &message), "Photo 2026-12-15 08.00.12 (3).jpg");
    // A photo and a video sent together are each the first of their kind.
    assert_eq!(name(&video(), &message), "Video 2026-12-15 08.00.12.mp4");
}

#[test]
fn the_time_is_the_zones_padded_and_dotted() {
    let tokyo = UtcOffset::from_hms(9, 0, 0).unwrap();
    assert_eq!(
        attachment_files::timestamp(SENT, &tokyo),
        "2026-12-15 17.00.12"
    );
    let early = 1_767_323_045_000; // 2026-01-02 03:04:05 UTC
    assert_eq!(
        attachment_files::timestamp(early, &UtcOffset::UTC),
        "2026-01-02 03.04.05"
    );
    // West of Greenwich, the evening before.
    let new_york = UtcOffset::from_hms(-5, 0, 0).unwrap();
    assert_eq!(
        attachment_files::timestamp(early, &new_york),
        "2026-01-01 22.04.05"
    );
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
    for (mime, kind, extension) in accepted {
        assert_eq!(
            attachment_files::extension(&with(1, kind, mime)),
            extension,
            "{mime}"
        );
    }
    // A parameter and a capital letter change nothing; a type the server does not take is the
    // kind's usual one.
    assert_eq!(
        attachment_files::extension(&with(1, "audio", "Audio/MP4; codecs=mp4a.40.2")),
        "m4a"
    );
    assert_eq!(
        attachment_files::extension(&with(1, "video", "video/x-unknown")),
        "mp4"
    );
    assert_eq!(
        attachment_files::extension(&AttachmentDto::new(1, "photo")),
        "jpg"
    );
}

#[test]
fn a_messages_time_comes_from_its_stamp() {
    let message = MessageDto::new(1, 42, 7, None, "", "2026-12-15T08:00:12Z");
    assert_eq!(attachment_files::sent_at(&message), Some(SENT));
    let unreadable = MessageDto::new(1, 42, 7, None, "", "yesterday");
    assert_eq!(attachment_files::sent_at(&unreadable), None);
}
