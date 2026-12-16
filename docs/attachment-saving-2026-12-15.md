# Saving attachments (issue #138)

**Written 2026-12-15** against `v1.4`, in answer to issue #138: *"We should improve work with attachments. Now we're
sharing it via share, but better to have the opportunity to save to the folder. The main request to attachments
workflow is be natural to environment: iOS, iPadOS, macOS, Android, Windows, Linux or Web."* The owner chose every
option below on 2026-12-15. The work is split by client: iOS #182, macOS #183, Android #184, Windows #185, Linux #186
and Web #187.

## What there was

An audit of all six clients on `v1.4` found the same gaps everywhere, in a different shape on each:

| Client | Viewer | Message menu | Clicking a file | After a save |
| --- | --- | --- | --- | --- |
| iPhone/iPad | Share only | Share (first attachment only); recordings: Save to Files | Quick Look | — |
| Mac | Save…, Share… | recordings only | opens it | nothing |
| Android | Save to gallery, Share, Copy image | Save to gallery (never a file), Share (first only) | opens it | a toast |
| Windows | Save…, Share… | recordings only | **saves** it | nothing |
| Linux | Save…, Copy | recordings only | Save… and Open buttons | nothing |
| Web | Save… | recordings only | downloads it | nothing |

- Each kind of attachment was saved from a different place, and some from nowhere: a sticker only on Android, a voice
  note with words on none of four clients.
- With several attachments, the menu acted on the FIRST.
- No desktop offered to show the saved file.
- A location has no bytes (the server answers 400 to a download), yet Android's menu offered Save and Share on it and
  iOS's offered Share: both always failed.
- Names: only `file` attachments carry one (`server/migrations/0010_attachment_files.sql`). The others were saved as
  `photo-34.jpg`; Apple named WebP `.jpg` and the web named WebP, HEIF and M4A `.bin`.

## The rule, on every client

- **What can be saved:** every attachment that is a file — photo, video, GIF, sticker, voice note or audio, video
  message, file. Never a location: it keeps "Open in Maps" and gets no Save and no Share.
- **Where:** the viewer, for the item on screen; and the message menu, for any attachment of the message. With one,
  the item saves it. With several, it first lists them and the person picks one. ("Save all" comes later.)
- **Feedback:** a save is confirmed; a failure says what failed. Desktops offer to show the saved file in its folder.
- **The name:** a file keeps its own. Everything else is `<kind> <yyyy-MM-dd HH.mm.ss>.<ext>`:
  - the kind word is the catalogue's own translated "Photo", "Video", "GIF", "Sticker", "Video message" or "Audio";
  - the time is when the message was sent, in the device's zone, Gregorian with ASCII digits, and with DOTS — `:` is
    not legal in a Windows file name, and the Finder shows it as `/`;
  - the second and later of the same kind in one message get ` (2)`, ` (3)` — counted per kind, so a photo and a
    video sent together are `Photo … .jpg` and `Video … .mp4`, and the viewer (which holds a message's photos, videos
    and GIFs) counts the same as the menu (which holds all of them);
  - the extension covers all 12 types the server accepts (`server/src/models.rs`, `ACCEPTED`), `.webp`, `.heif` and
    `.m4a` included.

  So `Photo 2026-12-15 08.00.12.jpg`, then `Photo 2026-12-15 08.00.12 (2).jpg`.

## Each client in its own way

| Client | Save | Afterwards |
| --- | --- | --- |
| iPhone/iPad | **Save to Photos** (photos, videos, GIFs; add-only access) and **Save to Files** (every kind; the document exporter) | "Saved to Photos" / "Saved to Files"; a refused Photos offers Settings |
| Mac | **Save…** in the right-click menu and ⌘S, the panel opening in Downloads | **Show in Finder** |
| Android | **Save to gallery** (photos, videos, GIFs, as before) and **Save to…** (every kind; the system file picker, so the person chooses the folder) | "Saved to gallery" / "Saved" |
| Windows | **Save as…** in the right-click menu and Ctrl+S, the picker opening in Downloads | **Show in folder** |
| Linux | **Save…** in the right-click menu and Ctrl+S, the dialog opening in Downloads | **Show in Files** |
| Web | **Download** in the ⋯ menu and the viewer; **Share…** on phones whose browser can share files | the browser's own |

Share stays where each client had it, and the Mac adds Share… to its right-click menu (#183); Linux has none (D12). On Windows a click on a file OPENS it, as everywhere
else; Save as… is in its menu.

## iPhone and iPad (#182)

- `Models/AttachmentSaving.swift` is the rule and the name, pure and shared with the Mac. `Core/AttachmentExport.swift`
  is the part that touches Photos (`PHPhotoLibrary`, `.addOnly` — the app already had
  `NSPhotoLibraryAddUsageDescription`) and the document exporter, with one wording of every outcome.
- The cache stays `Caches/files/<id>/<name>`. A save or share asks `localFileURL(for:named:)`, which adds a hard link
  under the saved name beside the cached bytes — the exporter and the share sheet both take the name from the URL,
  and a link costs no second copy of a 100 MB video.
- The menu gains Save to Photos and Save to Files on every message with a file (a recording keeps its one Save to
  Files). Several attachments open a save page — Back, then one row each — the way Safety opens its page.
- The viewer shares and saves by itself, with a capsule at the bottom saying how it went, and stays open behind the
  share sheet. It used to close first and hand the file to its opener, which is why a thread's viewer — opened with
  no one to hand it to — had a Share button that only closed it.
- A file tapped in a thread opens in Quick Look, as in the chat.

## Mac (#183)

- `MacViews/MacAttachmentExport.swift` is the Mac's Save…, Share… and open, shared by the photo window, the
  conversation and a thread. Save… is an `NSSavePanel` that opens in Downloads with the shared rule's name. The
  sandbox's container Downloads is a symbolic link to the real one, and it is resolved, so the panel shows the folder
  people know. `files.user-selected.read-write` covers the place picked: there is no Downloads entitlement.
- The right-click menu gains **Save…** for every attachment with a file and **Share…** for the first, as
  `AttachmentSaving.macMenu` says. With several, Save is a native submenu of them, which is the Mac's way of the
  phone's save page. A recording keeps its one Save… and no Share, as on the phone; words are what Copy is for.
- After a save: "Saved" with **Show in Finder**, in the strip over the composer, or at the bottom of the photo
  window. A failure is said there too. The window's Save… is also ⌘S.
- The share menu hangs from where the click was. It was shown at `.zero`, the window's bottom-left corner. A share
  whose bytes never came now says so instead of doing nothing.
- A file clicked in a thread opens in its app, as in the conversation, and a file no app can open says so.

## Android (#184)

- The rule and the name are in `util/AttachmentSaving.kt`, the phone's rule: `hasFile`, `offersGallery`,
  `shareTarget`, `choices` and `fileName`. The cache's own name (`fallbackFileName`) reads the same extension table,
  and names are cleaned by the same function.
- Two places to save: the gallery (`Pictures/Family`, `Movies/Family`) takes photos, videos and GIFs, and
  **Save to…** — the system's save screen, `ACTION_CREATE_DOCUMENT` — takes every kind, the person choosing the
  folder. `data/repo/DocumentSaver.kt` copies into the document the screen made, and deletes it again when the bytes
  never came; the chat and the thread both use it.
- The long-press menu gains **Save to gallery** where the gallery takes it, **Save to…** on every message with a
  file, and **Open with…** (the system's chooser) on a file. With several attachments a row opens a page of them —
  Back, then one row each — the way Safety opens its page; it used to act on the first only. **Share** hands over the
  first attachment with a file, never a location. A video message gets Share, as its full-screen viewer had; a voice
  message keeps its one Save to….
- The viewer's Save is a menu of the two; on a sticker or a video message, which the gallery does not take, it is
  Save to…. A save to a folder says "Saved", as a gallery save says "Saved to gallery".
- The thread screen opens a tapped file (it did nothing), its viewer has Save to… too, and every save, share and
  refused permission there is said in a toast. "Saving…" is translated; it was hard-coded English.

## Windows (#185)

- The rule is in `App.Logic/AttachmentFiles.cs`, where the tests reach it: `HasFile`, `ShareTarget`, `Choices`,
  `Files`, `KindWord`, `SaveName`, `SentAt`, `Timestamp` and `Extension`. `MessageMenu` gains `Share` and
  `OpenFile`, and its `Save` covers every attachment. `MediaAlbum` carries the send time, names the page on screen
  and knows Ctrl+S.
- The right-click menu gains **Save as…** for every attachment with a file, **Share…** for the first and
  **Open file** for a file. With several, Save as… is a submenu of them. A voice or video message gets Save as… and
  Share… too, as #185 asked, where the phone and the Mac give a recording no Share.
- The picker opens in Downloads with the shared rule's name. After a save: "Saved" with **Show in folder**, which
  opens File Explorer with the file selected, on the composer's line or in the viewer's bar, for 8 seconds. The save's
  result used to be thrown away.
- The viewer's Save… is also Ctrl+S. A failed save or share is said in its bar; it used to go through the page-load
  failure, which on a video message showed "Try again".
- A click on a file OPENS it in its app, from a copy in `%TEMP%\FamilyConnect\opened\<id>`, and a file no app opens
  says so. At launch, the last session's share copies and opened files are removed, with the loose files Open used
  to write at the folder's root — only those: `prepared\` and `round\` hold the sources of sends still queued.

## Linux (#186)

- The rule is in `fc-logic/src/attachment_files.rs`, the Windows rule without Share: `has_file`, `has_own_name`,
  `choices`, `files`, `kind_word`, `save_name`, `sent_at`, `timestamp` and `extension`. `message_menu` gains
  `OpenFile`, and its `Save` covers every message with a file.
- The right-click menu gains **Save…** for every attachment with a file, and **Open file** for a file. With several,
  each is a submenu of them; Save… used to save the first attachment only. `win.message-save` and the new
  `win.message-open-file` carry `(xx)`: the message's id and the attachment's. No Share (D12).
- The dialog starts in Downloads (`G_USER_DIRECTORY_DOWNLOAD`) with the shared rule's name. After a save: a "Saved"
  toast with **Show in Files** (`gtk::FileLauncher::open_containing_folder`), over the conversation, the thread or
  the viewer; the conversation and the thread gained an `adw::ToastOverlay` for it. A save that worked used to say
  nothing.
- The viewer's Save… is also Ctrl+S.
- A file row's Open button said the catalogue's "Open", which is the join policy's ADJECTIVE ("Offen", "Ouverte");
  it now says Open file. An open that fails says "Couldn't open that file." — it said "Couldn't save that file", or
  nothing when no app took it.

## Web (#187)

- The rule is `fc_text::saving` in the shared text crate, so CI tests it natively; the web client's own tests need a
  browser. `web/src/saving.rs` applies it to the tab's attachments and bytes.
- The ⋯ menu gains **Download** for every attachment with a file. With several, the word is a heading over them, each
  by its name or its numbered kind: the web's menus have no submenus. **Share…** is for the first, and shows only where
  the browser can share files (`navigator.canShare({files})`) and the tab already holds the bytes: `share()` has to run
  inside the click. A recording keeps its one Download and no Share, as on the phone. A location gets neither.
- The viewer's Save… is now **Download**, with Share… beside it on the same terms.
- A download is named by the shared rule. The old name rule gave WebP, HEIF and `audio/m4a` the extension `.bin`.
- A file row downloads at once when the tab has the bytes, while the click is still live; otherwise when they arrive.
- Afterwards: the browser's own download list. A download or a share that fails says so under the composer;
  dismissing the share sheet is not a failure.

## Later

- "Save all" for an album.
- Progress and cancel for a large download: every client reads the whole original — up to 100 MB — into memory first.
- Dragging attachments out where that is missing (iPad, Android, Windows, the web).
