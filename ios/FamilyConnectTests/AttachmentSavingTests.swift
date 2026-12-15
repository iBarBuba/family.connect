//
//  AttachmentSavingTests.swift
//  FamilyConnectTests
//
//  Saving attachments (#138): what can be saved where, what the menu
//  offers, and what the saved file is called.
//

import Foundation
import Testing
@testable import FamilyConnect

@Suite("Saving attachments (#138)")
struct AttachmentSavingTests {

    // MARK: - Fixtures

    private func make(
        _ id: Int64, _ kind: String, _ mime: String, name: String? = nil,
        sticker: Bool = false, round: Bool = false, animation: Bool = false
    ) -> AttachmentDTO {
        AttachmentDTO(
            id: id, kind: kind, mime: mime, size: 100, width: nil, height: nil,
            durationMS: nil, hasPreview: false, name: name,
            latitude: kind == "location" ? 51.5 : nil, longitude: kind == "location" ? -0.1 : nil,
            accuracyM: nil, sticker: sticker, isRound: round, animation: animation)
    }

    private var photo: AttachmentDTO { make(1, "photo", "image/jpeg") }
    private var video: AttachmentDTO { make(2, "video", "video/mp4") }
    private var gif: AttachmentDTO { make(3, "video", "video/mp4", animation: true) }
    private var sticker: AttachmentDTO { make(4, "photo", "image/webp", sticker: true) }
    private var round: AttachmentDTO { make(5, "video", "video/mp4", round: true) }
    private var audio: AttachmentDTO { make(6, "audio", "audio/mp4") }
    private var file: AttachmentDTO { make(7, "file", "application/pdf", name: "Invoice 2026.pdf") }
    private var location: AttachmentDTO { make(8, "location", "application/json") }

    /// The English words, so the names do not depend on the test run's
    /// language — the real ones come from the catalogue.
    private func english(_ attachment: AttachmentDTO) -> String {
        if attachment.sticker { return "Sticker" }
        if attachment.isRound { return "Video message" }
        if attachment.isAnimation { return "GIF" }
        if attachment.isVideo { return "Video" }
        if attachment.isAudio { return "Audio" }
        return "Photo"
    }

    /// 2026-12-15 08:00:12 UTC.
    private let sent = Date(timeIntervalSince1970: 1_797_321_612)
    private let utc = TimeZone(identifier: "UTC")!

    // MARK: - What can be saved where

    @Test("every kind with a file can be saved to Files; a location cannot")
    func filesTakeEverythingButALocation() {
        for attachment in [photo, video, gif, sticker, round, audio, file] {
            #expect(AttachmentSaving.hasFile(attachment), "\(attachment.kind)")
        }
        #expect(!AttachmentSaving.hasFile(location))
    }

    @Test("Photos takes photos, videos and GIFs — not stickers, recordings or files")
    func photosTakesPicturesAndVideos() {
        #expect(AttachmentSaving.offersPhotos(photo))
        #expect(AttachmentSaving.offersPhotos(video))
        #expect(AttachmentSaving.offersPhotos(gif))
        #expect(!AttachmentSaving.offersPhotos(sticker))
        #expect(!AttachmentSaving.offersPhotos(round))
        #expect(!AttachmentSaving.offersPhotos(audio))
        #expect(!AttachmentSaving.offersPhotos(file))
        #expect(!AttachmentSaving.offersPhotos(location))
    }

    @Test("Share hands over the first attachment with a file, never a location")
    func shareSkipsALocation() {
        #expect(AttachmentSaving.shareTarget([location]) == nil)
        #expect(AttachmentSaving.shareTarget([location, photo])?.id == photo.id)
        #expect(AttachmentSaving.shareTarget([photo, location])?.id == photo.id)
        #expect(AttachmentSaving.shareTarget([]) == nil)
    }

    @Test("the save page lists each target, numbered when a kind repeats")
    func choicesAreLabelled() {
        let second = make(11, "photo", "image/jpeg")
        let message = [photo, second, video, file, location]
        let photos = AttachmentSaving.choices(message, to: .photos, word: english)
        #expect(photos.map(\.label) == ["Photo 1", "Photo 2", "Video"])
        let files = AttachmentSaving.choices(message, to: .files, word: english)
        #expect(files.map(\.label) == ["Photo 1", "Photo 2", "Video", "Invoice 2026.pdf"])
        #expect(files.map(\.systemImage) == ["photo", "photo", "video", "doc"])
        #expect(AttachmentSaving.choices([location], to: .files, word: english).isEmpty)
    }

    // MARK: - The name

    @Test("a nameless attachment is named by its kind and when it was sent")
    func nameIsKindAndTime() {
        func name(_ attachment: AttachmentDTO, in list: [AttachmentDTO]? = nil) -> String {
            AttachmentSaving.fileName(
                for: attachment, in: list ?? [attachment], sentAt: sent, timeZone: utc, word: english)
        }
        #expect(name(photo) == "Photo 2026-12-15 08.00.12.jpg")
        #expect(name(video) == "Video 2026-12-15 08.00.12.mp4")
        #expect(name(gif) == "GIF 2026-12-15 08.00.12.mp4")
        #expect(name(sticker) == "Sticker 2026-12-15 08.00.12.webp")
        #expect(name(round) == "Video message 2026-12-15 08.00.12.mp4")
        #expect(name(audio) == "Audio 2026-12-15 08.00.12.m4a")
    }

    @Test("a file keeps its own name, cleaned for the filesystem")
    func fileKeepsItsName() {
        #expect(AttachmentSaving.fileName(for: file, in: [file], sentAt: sent, word: english)
            == "Invoice 2026.pdf")
        let hostile = make(9, "file", "application/pdf", name: "../notes/a:b.pdf")
        #expect(AttachmentSaving.fileName(for: hostile, in: [hostile], sentAt: sent, word: english)
            == "_notes_a_b.pdf")
    }

    @Test("the second and later of a kind in one message are numbered")
    func severalOfAKindAreNumbered() {
        let second = make(12, "photo", "image/jpeg")
        let third = make(13, "photo", "image/png")
        let message = [photo, video, second, file, third]
        func name(_ attachment: AttachmentDTO) -> String {
            AttachmentSaving.fileName(
                for: attachment, in: message, sentAt: sent, timeZone: utc, word: english)
        }
        #expect(name(photo) == "Photo 2026-12-15 08.00.12.jpg")
        #expect(name(second) == "Photo 2026-12-15 08.00.12 (2).jpg")
        #expect(name(third) == "Photo 2026-12-15 08.00.12 (3).png")
        // Another kind starts its own count.
        #expect(name(video) == "Video 2026-12-15 08.00.12.mp4")
    }

    @Test("the time is the device's, padded, Gregorian and with dots")
    func timeFormat() {
        #expect(AttachmentSaving.timestamp(sent, timeZone: utc) == "2026-12-15 08.00.12")
        let tokyo = TimeZone(identifier: "Asia/Tokyo")!
        #expect(AttachmentSaving.timestamp(sent, timeZone: tokyo) == "2026-12-15 17.00.12")
        // 2027-01-02 03:04:05 UTC: every field one digit before padding.
        let early = Date(timeIntervalSince1970: 1_798_859_045)
        #expect(AttachmentSaving.timestamp(early, timeZone: utc) == "2027-01-02 03.04.05")
    }

    @Test("every type the server accepts gets its own extension")
    func extensions() {
        let table: [(String, String, String)] = [
            ("photo", "image/jpeg", "jpg"), ("photo", "image/png", "png"),
            ("photo", "image/heic", "heic"), ("photo", "image/heif", "heif"),
            ("photo", "image/webp", "webp"),
            ("video", "video/mp4", "mp4"), ("video", "video/quicktime", "mov"),
            ("audio", "audio/mp4", "m4a"), ("audio", "audio/m4a", "m4a"),
            ("audio", "audio/mpeg", "mp3"), ("audio", "audio/wav", "wav"),
            ("audio", "audio/ogg", "ogg"),
        ]
        for (kind, mime, ext) in table {
            #expect(AttachmentSaving.fileExtension(for: make(1, kind, mime)) == ext, "\(mime)")
        }
        // The cache's fallback name reads the same table: WebP used to be `.jpg`.
        #expect(ChatSyncCoordinator.fallbackName(for: make(9, "photo", "image/webp")) == "photo-9.webp")
    }

    // MARK: - The saved name on disk

    @Test("a saved name is a second link to the cached bytes, beside them")
    func linkedCopyNamesTheBytes() throws {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("AttachmentSavingTests-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let cached = directory.appendingPathComponent("photo-1.jpg")
        try Data("bytes".utf8).write(to: cached)

        let named = ChatSyncCoordinator.linkedCopy(of: cached, named: "Photo 2026-12-15 08.00.12.jpg")
        #expect(named.deletingLastPathComponent().standardizedFileURL
            == directory.standardizedFileURL)
        #expect(named.lastPathComponent == "Photo 2026-12-15 08.00.12.jpg")
        #expect(try Data(contentsOf: named) == Data("bytes".utf8))
        // Again: the same file, not an error.
        #expect(ChatSyncCoordinator.linkedCopy(of: cached, named: "Photo 2026-12-15 08.00.12.jpg") == named)
        // Its own name: itself.
        #expect(ChatSyncCoordinator.linkedCopy(of: cached, named: "photo-1.jpg") == cached)
        // A name off the wire cannot climb out of the directory.
        let hostile = ChatSyncCoordinator.linkedCopy(of: cached, named: "../escape.jpg")
        #expect(hostile.deletingLastPathComponent().standardizedFileURL
            == directory.standardizedFileURL)
    }

    // MARK: - The album carries the time

    @Test("the viewer's album keeps when the message was sent as it pages")
    func albumCarriesSentAt() throws {
        let album = AttachmentAlbum(items: [photo, video], index: 0, sentAt: sent)
        #expect(album.next().sentAt == sent)
        #expect(album.next().previous().sentAt == sent)
        // A window's album saved before #138 has no time, and still opens.
        var json = try JSONSerialization.jsonObject(with: JSONEncoder().encode(album)) as! [String: Any]
        json.removeValue(forKey: "sentAt")
        let old = try JSONDecoder().decode(
            AttachmentAlbum.self, from: JSONSerialization.data(withJSONObject: json))
        #expect(old.sentAt == nil)
        #expect(old.items.count == 2)
    }

    // MARK: - The phone's menu

    #if os(iOS)
    private func rows(_ size: CGSize) -> Int {
        Int(((size.height + 1) / 45).rounded())
    }

    @Test("a photo with words: Reply, Copy, Share, Save to Photos, Save to Files")
    func photoMenu() {
        #expect(rows(MessageContextMenu.size(
            canReply: true, canCopy: true, photoTargets: 1, fileTargets: 1)) == 5)
        // A file: Files only.
        #expect(rows(MessageContextMenu.size(
            canReply: true, canCopy: false, fileTargets: 1)) == 3)
    }

    @Test("a location on its own offers no Share and no Save")
    func locationMenu() {
        #expect(rows(MessageContextMenu.size(canReply: true, canCopy: false, canShare: false)) == 1)
    }

    @Test("several attachments: the save page is Back and one row each")
    func savePage() {
        #expect(rows(MessageContextMenu.size(
            canReply: true, page: .save(.photos), photoTargets: 3, fileTargets: 4)) == 4)
        #expect(rows(MessageContextMenu.size(
            canReply: true, page: .save(.files), photoTargets: 3, fileTargets: 4)) == 5)
    }

    @Test("a recording keeps its own menu: one Save to Files, no Save to Photos")
    func recordingMenu() {
        #expect(rows(MessageContextMenu.size(
            canReply: true, isRecording: true, photoTargets: 1, fileTargets: 1)) == 2)
    }

    @Test("the most a main page holds is eight rows")
    func largestMenu() {
        #expect(rows(MessageContextMenu.size(
            canReply: true, canViewThread: true, canEdit: true, canCopy: true,
            canAddFact: true, photoTargets: 2, fileTargets: 3)) == 8)
    }
    #endif

    // MARK: - An empty name is no name

    @Test("an empty name is no name: labelled, named and numbered by its kind")
    func emptyNameIsNoName() {
        let blank = make(9, "photo", "image/jpeg", name: "")
        #expect(AttachmentSaving.choices([photo, blank], to: .files, word: english).map(\.label)
            == ["Photo 1", "Photo 2"])
        #expect(AttachmentSaving.fileName(
            for: blank, in: [photo, blank], sentAt: sent, timeZone: utc, word: english)
            == "Photo 2026-12-15 08.00.12 (2).jpg")
    }

    // MARK: - The Mac's menu (#183)

    @Test("the Mac: Save… and Share… for a photo; nothing for a location")
    func macMenuOneAttachment() {
        let one = AttachmentSaving.macMenu([photo], isRecording: false, word: english)
        #expect(one.saveChoices.map(\.attachment.id) == [photo.id])
        #expect(one.shareTarget?.id == photo.id)

        let place = AttachmentSaving.macMenu([location], isRecording: false, word: english)
        #expect(place.saveChoices.isEmpty)
        #expect(place.shareTarget == nil)
    }

    @Test("the Mac: several attachments make Save a submenu, Share the first file")
    func macMenuSeveral() {
        let second = make(10, "photo", "image/jpeg")
        let menu = AttachmentSaving.macMenu(
            [location, photo, second, file], isRecording: false, word: english)
        #expect(menu.saveChoices.map(\.label) == ["Photo 1", "Photo 2", "Invoice 2026.pdf"])
        #expect(menu.shareTarget?.id == photo.id)
    }

    @Test("the Mac: a recording keeps its one Save… and gets no Share…")
    func macMenuRecording() {
        let menu = AttachmentSaving.macMenu([audio], isRecording: true, word: english)
        #expect(menu.saveChoices.map(\.attachment.id) == [audio.id])
        #expect(menu.shareTarget == nil)
    }

    #if os(macOS)
    @Test("the Mac's save panel opens in the person's Downloads, not the container's")
    func downloadsIsTheRealOne() throws {
        let downloads = try #require(MacAttachmentExport.downloadsFolder)
        #expect(downloads.lastPathComponent == "Downloads")
        #expect(!downloads.path.contains("/Library/Containers/"))
    }

    @Test("saving over a file the panel agreed to replace replaces it")
    func saveReplaces() throws {
        let folder = FileManager.default.temporaryDirectory
            .appendingPathComponent("mac-save-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let source = folder.appendingPathComponent("source.jpg")
        let destination = folder.appendingPathComponent("Photo 2026-12-15 08.00.12.jpg")
        try Data("new".utf8).write(to: source)
        try Data("old".utf8).write(to: destination)

        try MacAttachmentExport.write(source, to: destination)
        #expect(try Data(contentsOf: destination) == Data("new".utf8))
        // The cached bytes stay where they were.
        #expect(FileManager.default.fileExists(atPath: source.path))
    }

    @Test("each door says its own words when the bytes do not come")
    func notDownloadedWording() {
        let words = [MacAttachmentExport.Action.save, .share, .open].map(\.notDownloaded)
        #expect(Set(words).count == 3)
    }
    #endif
}
