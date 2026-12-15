//
//  AttachmentSaving.swift
//  FamilyConnect
//
//  What can be saved, where to, and under what name (#138; the design is
//  docs/attachment-saving-2026-12-15.md).
//
//  ONE rule on every client: every attachment that is a file can be saved,
//  from the viewer and from the message menu. A location is not a file —
//  everything it has is carried on the attachment itself, and asking the
//  server for its bytes is a 400 — so it gets neither Save nor Share.
//
//  Pure and nonisolated so the menu, the viewer and the tests all read the
//  same answers. Android, Windows, Linux and the web carry the same rule
//  and the same name in their own languages.
//

import Foundation

nonisolated enum AttachmentSaving {

    /// Where a save goes. Photos is the library, Files the system's
    /// document picker (and on the Mac, the save panel).
    enum Destination: Hashable, Sendable {
        case photos
        case files
    }

    /// One attachment the menu's save page can offer: what it saves, and
    /// what its row says.
    struct Choice: Hashable, Sendable {
        let attachment: AttachmentDTO
        let label: String
        let systemImage: String
    }

    // MARK: - What can be saved

    /// Whether the attachment is a file at all. Everything but a location.
    static func hasFile(_ attachment: AttachmentDTO) -> Bool {
        !attachment.isLocation
    }

    /// Whether Photos takes it: photos, videos and GIFs (a GIF is a silent
    /// MP4, so Photos keeps it as a video). Not a sticker, which is a
    /// family's picture of a different kind, and not a video message,
    /// which is a recording — both go to Files.
    static func offersPhotos(_ attachment: AttachmentDTO) -> Bool {
        guard !attachment.sticker, !attachment.isRound else { return false }
        return attachment.kind == AttachmentDTO.Kind.photo || attachment.isVideo
    }

    /// The attachments of a message a save to `destination` can act on, in
    /// the message's order.
    static func targets(
        _ attachments: [AttachmentDTO], to destination: Destination
    ) -> [AttachmentDTO] {
        switch destination {
        case .photos: attachments.filter(offersPhotos)
        case .files: attachments.filter(hasFile)
        }
    }

    /// What Share hands over: the first attachment with a file, never a
    /// location (#138 — a location's Share asked the server for bytes it
    /// has never had, and always failed).
    static func shareTarget(_ attachments: [AttachmentDTO]) -> AttachmentDTO? {
        attachments.first(where: hasFile)
    }

    /// The rows of the menu's save page — one per target, labelled so that
    /// two photos can be told apart: a file by its own name, anything else
    /// by its kind, numbered when there are several of that kind.
    static func choices(
        _ attachments: [AttachmentDTO], to destination: Destination,
        word: (AttachmentDTO) -> String = kindWord
    ) -> [Choice] {
        let targets = targets(attachments, to: destination)
        var counts: [String: Int] = [:]
        for target in targets where !hasOwnName(target) { counts[word(target), default: 0] += 1 }
        var seen: [String: Int] = [:]
        return targets.map { target in
            let label: String
            if let name = target.name, hasOwnName(target) {
                label = name
            } else {
                let kind = word(target)
                seen[kind, default: 0] += 1
                // The number goes after the word with a plain space, as
                // "1 of 3" never could: it reads in every language the
                // app speaks without a sentence of its own.
                label = (counts[kind] ?? 0) > 1 ? "\(kind) \(seen[kind] ?? 1)" : kind
            }
            return Choice(attachment: target, label: label, systemImage: systemImage(for: target))
        }
    }

    /// The symbol for an attachment's row on the save page.
    static func systemImage(for attachment: AttachmentDTO) -> String {
        if attachment.isFile { return "doc" }
        if attachment.isAudio { return "waveform" }
        if attachment.isRound { return "video.circle" }
        if attachment.isVideo { return "video" }
        if attachment.sticker { return "face.smiling" }
        return "photo"
    }

    /// The Mac's right-click menu (#183): Save… for every attachment with
    /// a file — a submenu of them when there are several — and Share… for
    /// the first. A recording keeps its one Save… and no Share (#79), as on
    /// the phone.
    struct MacMenu: Equatable, Sendable {
        let saveChoices: [Choice]
        let shareTarget: AttachmentDTO?
    }

    static func macMenu(
        _ attachments: [AttachmentDTO], isRecording: Bool,
        word: (AttachmentDTO) -> String = kindWord
    ) -> MacMenu {
        MacMenu(
            saveChoices: choices(attachments, to: .files, word: word),
            shareTarget: isRecording ? nil : shareTarget(attachments))
    }

    // MARK: - The name

    /// Whether the attachment came with a name of its own — a file. An
    /// empty one is no name, in the labels and the numbering alike.
    static func hasOwnName(_ attachment: AttachmentDTO) -> Bool {
        !(attachment.name ?? "").isEmpty
    }

    /// What the saved file is called.
    ///
    /// A file keeps its own name. A photo, video, GIF, sticker, video
    /// message or audio has none, so it is named by its kind and when the
    /// message was sent — `Photo 2026-12-15 08.00.12.jpg` — the way the
    /// system names a screenshot, instead of `photo-34.jpg`, which says
    /// nothing to anybody. The second and later of the same kind in one
    /// message get ` (2)`, ` (3)`, so an album saves as different files.
    ///
    /// `attachments` is the message's whole list (or the viewer's album,
    /// which holds every photo, video and GIF of it — so both count the
    /// same). The time is in the device's zone, with dots: a colon is not
    /// a legal character in a Windows file name, and the Finder shows it
    /// as a slash.
    static func fileName(
        for attachment: AttachmentDTO, in attachments: [AttachmentDTO], sentAt: Date,
        timeZone: TimeZone = .current, word: (AttachmentDTO) -> String = kindWord
    ) -> String {
        if let name = attachment.name, hasOwnName(attachment) {
            return ChatSyncCoordinator.safeFileName(name)
        }
        let kind = word(attachment)
        let siblings = attachments.filter { !hasOwnName($0) && word($0) == kind }
        let position = (siblings.firstIndex { $0.id == attachment.id } ?? 0) + 1
        let suffix = position > 1 ? " (\(position))" : ""
        let stamp = timestamp(sentAt, timeZone: timeZone)
        return ChatSyncCoordinator.safeFileName(
            "\(kind) \(stamp)\(suffix).\(fileExtension(for: attachment))")
    }

    /// The kind's own word, from the catalogue every client shares.
    static func kindWord(_ attachment: AttachmentDTO) -> String {
        if attachment.sticker { return String(localized: "Sticker") }
        if attachment.isRound { return String(localized: "Video message") }
        if attachment.isAnimation { return String(localized: "GIF") }
        if attachment.isVideo { return String(localized: "Video") }
        if attachment.isAudio { return String(localized: "Audio") }
        return String(localized: "Photo")
    }

    /// `yyyy-MM-dd HH.mm.ss`, Gregorian and ASCII digits whatever the
    /// device's own calendar and numbering are: a file name is read by
    /// other software too.
    static func timestamp(_ date: Date, timeZone: TimeZone) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let parts = calendar.dateComponents(
            [.year, .month, .day, .hour, .minute, .second], from: date)
        func two(_ value: Int?) -> String {
            let value = value ?? 0
            return value < 10 ? "0\(value)" : "\(value)"
        }
        return "\(parts.year ?? 1970)-\(two(parts.month))-\(two(parts.day)) "
            + "\(two(parts.hour)).\(two(parts.minute)).\(two(parts.second))"
    }

    /// The extension for an attachment's type — every type the server
    /// accepts (docs/protocol.md), so nothing it sends is saved as
    /// something else. WebP is how stickers usually arrive, and used to
    /// fall through to `.jpg`.
    static func fileExtension(for attachment: AttachmentDTO) -> String {
        switch attachment.mime.lowercased() {
        case "image/jpeg": "jpg"
        case "image/png": "png"
        case "image/heic": "heic"
        case "image/heif": "heif"
        case "image/webp": "webp"
        case "video/mp4": "mp4"
        case "video/quicktime": "mov"
        case "audio/mp4", "audio/m4a", "audio/x-m4a": "m4a"
        case "audio/mpeg": "mp3"
        case "audio/ogg": "ogg"
        case "audio/aac": "aac"
        case "audio/wav", "audio/x-wav": "wav"
        default: attachment.isVideo ? "mp4" : attachment.isAudio ? "m4a" : "jpg"
        }
    }
}
