//
//  MacAttachmentExport.swift
//  FamilyConnect
//
//  The Mac's Save…, Share… and open for an attachment (#183, the Mac part
//  of #138), shared by the viewer window, the conversation and a thread.
//
//  Save… is an NSSavePanel that opens in Downloads with the name the shared
//  rule gives (`AttachmentSaving.fileName`) — the person picks the folder,
//  and the sandbox's `files.user-selected.read-write` covers exactly the
//  place they picked, so no Downloads entitlement is needed. A save is
//  confirmed with "Saved" and a Show in Finder that selects the file.
//  Share… is NSSharingServicePicker, shown where the click was — not at a
//  window's corner — and a file that could not be fetched says so instead
//  of the button doing nothing.
//
//  Every surface says the outcome in its own place: the viewer in a capsule
//  and an alert, the conversation and a thread in the strip over the
//  composer. This file only decides what happened.
//

#if os(macOS)

import AppKit
import SwiftUI

enum MacAttachmentExport {

    /// What a menu item or a viewer button asks for one attachment.
    enum Action: Hashable, Sendable {
        case save
        case share
        case open

        /// What is said when the bytes could not be fetched — the three
        /// wordings the Mac already used for the three doors.
        var notDownloaded: String {
            switch self {
            case .save: String(localized: "The file could not be downloaded.")
            case .share: String(localized: "Couldn't download that to share.")
            case .open: String(localized: "Couldn't download that file.")
            }
        }
    }

    /// How it went.
    enum Outcome: Equatable {
        /// Written where the person chose: confirm, with Show in Finder.
        case saved(URL)
        /// The panel was closed: nothing to say.
        case cancelled
        /// The share picker or the file's app has it: nothing to say either.
        case handedOver
        /// Something went wrong, in words to show.
        case failed(String)
    }

    /// Where the share picker is shown: the window and the point the click
    /// was at, captured when the item is chosen — the bytes may take a
    /// while, and by then the pointer has moved on.
    struct Anchor {
        weak var window: NSWindow?
        let point: NSPoint

        @MainActor static func here() -> Anchor {
            Anchor(window: NSApp.keyWindow, point: NSEvent.mouseLocation)
        }
    }

    /// Fetch the bytes if this Mac does not have them, then do `action`.
    /// `busy` is told when the fetch starts and ends, so a surface can say
    /// "Preparing…" for a large file — and stop saying it before a panel
    /// goes up.
    @MainActor
    static func perform(
        _ action: Action, on attachment: AttachmentDTO, named name: String,
        from anchor: Anchor, coordinator: ChatSyncCoordinator,
        busy: (Bool) -> Void = { _ in }
    ) async -> Outcome {
        busy(true)
        // Share hands the file over under its saved name (a hard link
        // beside the cached bytes, #182) — the picker and whatever takes it
        // read the name from the URL. Save names it in the panel, and open
        // wants the file as it is.
        let file = await coordinator.localFileURL(
            for: attachment, named: action == .share ? name : nil)
        busy(false)
        guard let file else { return .failed(action.notDownloaded) }
        switch action {
        case .save:
            return save(from: file, named: name)
        case .share:
            return share(file, from: anchor)
        case .open:
            return NSWorkspace.shared.open(file)
                ? .handedOver
                : .failed(String(localized: "Couldn't open that file."))
        }
    }

    /// NSSavePanel, not a fixed folder: on a Mac "save" means the person
    /// picks where. It opens in Downloads, with the shared rule's name.
    @MainActor
    static func save(from source: URL, named name: String) -> Outcome {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = name
        if let downloads = downloadsFolder { panel.directoryURL = downloads }
        guard panel.runModal() == .OK, let destination = panel.url else { return .cancelled }
        do {
            try write(source, to: destination)
            return .saved(destination)
        } catch {
            // Never swallowed: a refused write that said nothing looked
            // exactly like a click that had not registered.
            return .failed(error.localizedDescription)
        }
    }

    /// Copy over whatever is there: the panel has already asked about
    /// replacing it, and the person said yes. A missing file is the normal
    /// case, so only a real removal failure counts.
    nonisolated static func write(_ source: URL, to destination: URL) throws {
        let files = FileManager.default
        if files.fileExists(atPath: destination.path) {
            try files.removeItem(at: destination)
        }
        try files.copyItem(at: source, to: destination)
    }

    /// The person's Downloads folder. In the sandbox the system answers
    /// with the container's own Downloads, which is a symbolic link to the
    /// real one — resolved, so the panel shows the folder people know.
    nonisolated static var downloadsFolder: URL? {
        FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)
            .first?.resolvingSymlinksInPath()
    }

    /// The Finder, with the saved file selected.
    @MainActor
    static func showInFinder(_ url: URL) {
        NSWorkspace.shared.activateFileViewerSelecting([url])
    }

    /// The Mac's own share menu, at the point the click was. It used to be
    /// shown at `.zero` — the window's bottom-left corner, far from
    /// anything the person was looking at.
    @MainActor
    private static func share(_ url: URL, from anchor: Anchor) -> Outcome {
        guard let window = anchor.window ?? NSApp.keyWindow,
              // The frame view, not the content view: a toolbar button's
              // click is above the content, and the picker should hang
              // from the button.
              let view = window.contentView?.superview ?? window.contentView
        else { return .failed(String(localized: "Couldn't download that to share.")) }
        let point = view.convert(window.convertPoint(fromScreen: anchor.point), from: nil)
        let rect = NSRect(x: point.x - 1, y: point.y - 1, width: 2, height: 2)
        NSSharingServicePicker(items: [url]).show(relativeTo: rect, of: view, preferredEdge: .minY)
        return .handedOver
    }
}

/// "Saved", with the way to the file — the confirmation every Mac surface
/// shows after a save, the same words and the same button.
struct MacSavedNotice: View {
    let url: URL

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "checkmark.circle.fill")
                .foregroundStyle(.green)
                .accessibilityHidden(true)
            Text("Saved")
            Spacer(minLength: 0)
            Button("Show in Finder") { MacAttachmentExport.showInFinder(url) }
                .buttonStyle(.borderless)
        }
        .font(.callout)
    }
}

#endif
