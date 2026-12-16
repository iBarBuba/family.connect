//! Save… and Open for an attachment (shell-design §8.1, §8.2; #186): the ORIGINAL's bytes through
//! the `AttachmentCache` — never the preview a bubble draws — then `gtk::FileDialog::save_future`
//! starting in the person's Downloads folder with the shared rule's name suggested
//! (`attachment_files::save_name`), or `gtk::FileLauncher` on a copy under its real name in the
//! cache's `opened/` folder.
//!
//! A save is CONFIRMED and a failure is SAID, never swallowed (the Mac's "Saved" and
//! `saveFailure`): [`report`] shows "Saved" with Show in Files, or the sentence, as a toast over
//! whatever the asking widget sits in — the conversation, the thread, the viewer — and as an alert
//! only where there is no toast to be had. A dismissed dialog is no failure.

use std::path::{Path, PathBuf};

use adw::prelude::*;
use fc_core::protocol::{AttachmentDto, MessageDto};
use fc_core::text::string_catalog::StringCatalog;
use fc_logic::attachment_files;

use crate::shell::Shell;

/// Where opened copies are written, under the cache folder: one folder per attachment, so two files
/// called `scan.pdf` never meet.
pub const OPENED_FOLDER: &str = "opened";

/// How long "Saved" stays: long enough to reach Show in Files.
const SAVED_SECONDS: u32 = 8;

/// How a save or an open went.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Saved here: "Saved", with Show in Files.
    Saved(gio::File),
    /// Opened by whatever opens that kind of file: nothing to say.
    Done,
    /// The person dismissed the dialog: nothing to say.
    Dismissed,
    /// The sentence to show.
    Failed(String),
}

/// The original's bytes, or `None` for a download that failed — each caller says so in its own
/// words.
async fn original(attachment: &AttachmentDto) -> Option<Vec<u8>> {
    let connection = Shell::get().connection()?;
    match connection.attachments.bytes(attachment, false).await {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            crate::fc_info!(
                "save: attachment {} not fetched ({})",
                attachment.id,
                error.code
            );
            None
        }
    }
}

/// Save…: the original, written where the person chooses, offered as `name`.
pub async fn save(parent: Option<gtk::Window>, attachment: &AttachmentDto, name: &str) -> Outcome {
    let shell = Shell::get();
    let say = &shell.say;
    let Some(bytes) = original(attachment).await else {
        return Outcome::Failed(say.get("The file could not be downloaded.").to_string());
    };
    let dialog = gtk::FileDialog::builder()
        .modal(true)
        .initial_name(attachment_files::safe_file_name(name))
        .build();
    // Downloads, where the other clients start too — it used to start wherever GTK last was.
    if let Some(downloads) = downloads_folder() {
        dialog.set_initial_folder(Some(&gio::File::for_path(downloads)));
    }
    let file = match dialog.save_future(parent.as_ref()).await {
        Ok(file) => file,
        Err(_) => return Outcome::Dismissed,
    };
    match write(&file, bytes).await {
        Ok(()) => Outcome::Saved(file),
        Err(()) => Outcome::Failed(say.get("Couldn't save that file").to_string()),
    }
}

/// The person's Downloads folder (`G_USER_DIRECTORY_DOWNLOAD`), when it is set and is there.
fn downloads_folder() -> Option<PathBuf> {
    glib::user_special_dir(glib::UserDirectory::Downloads).filter(|folder| folder.is_dir())
}

/// Writes `bytes` to `file` whole (`replace_contents`, which renames into place).
pub async fn write(file: &gio::File, bytes: Vec<u8>) -> Result<(), ()> {
    let written = file
        .replace_contents_future(
            bytes,
            None,
            false,
            gio::FileCreateFlags::REPLACE_DESTINATION,
        )
        .await;
    written.map(|_| ()).map_err(|(_, error)| {
        crate::fc_warn!(
            "save: the write failed ({:?})",
            error.kind::<gio::IOErrorEnum>()
        );
    })
}

/// Open: a copy under its real name, handed to whatever opens that kind of file here. Nothing that
/// opens it is SAID — it used to be silent, and a copy that could not be written said "Couldn't
/// save that file", which is not what had been asked.
pub async fn open(parent: Option<gtk::Window>, attachment: &AttachmentDto) -> Outcome {
    let shell = Shell::get();
    let Some(bytes) = original(attachment).await else {
        return Outcome::Failed(shell.say.get("Couldn't download that file.").to_string());
    };
    let cannot = || Outcome::Failed(shell.say.get("Couldn't open that file.").to_string());
    let folder = opened_folder(shell.paths.cache_dir(), attachment.id);
    if let Err(error) = crate::services::files::private_dir(&folder) {
        crate::fc_warn!("open: no folder for the copy ({})", error.kind());
        return cannot();
    }
    let file = gio::File::for_path(folder.join(suggested_name(attachment)));
    if write(&file, bytes).await.is_err() {
        return cannot();
    }
    let launcher = gtk::FileLauncher::new(Some(&file));
    match launcher.launch_future(parent.as_ref()).await {
        Ok(()) => Outcome::Done,
        Err(error) => match error.kind::<gtk::DialogError>() {
            // The portal's app chooser, closed: the person changed their mind.
            Some(gtk::DialogError::Dismissed | gtk::DialogError::Cancelled) => Outcome::Dismissed,
            other => {
                crate::fc_info!("open: not launched ({other:?})");
                cannot()
            }
        },
    }
}

/// The Files app at the saved file's folder, the file selected (`open_containing_folder`).
pub fn show_in_files(parent: Option<gtk::Window>, file: gio::File) {
    glib::spawn_future_local(async move {
        let launcher = gtk::FileLauncher::new(Some(&file));
        if let Err(error) = launcher
            .open_containing_folder_future(parent.as_ref())
            .await
        {
            crate::fc_info!(
                "save: the folder was not shown ({:?})",
                error.kind::<gtk::DialogError>()
            );
        }
    });
}

/// The name a dragged-out attachment is offered under: its own, or one made from its kind and type
/// — never a path, never a character a USB stick refuses (`attachment_files::safe_file_name`).
pub fn suggested_name(attachment: &AttachmentDto) -> String {
    attachment_files::safe_file_name(&attachment_files::file_name(attachment))
}

/// The shared rule's name for one of `message`'s attachments: its own, or its kind and when the
/// message was sent, in the reader's zone (#138).
pub fn save_name(attachment: &AttachmentDto, message: &MessageDto) -> String {
    let shell = Shell::get();
    let sent = attachment_files::sent_at(message).unwrap_or_else(now);
    attachment_files::save_name(
        attachment,
        message.media(),
        sent,
        shell.zone.as_ref(),
        shell.say.as_ref(),
    )
}

/// Now, in milliseconds since the epoch: the time of a message whose stamp is not one.
pub fn now() -> i64 {
    glib::real_time() / 1000
}

/// Save… one of `message`'s attachments and say how it went over `anchor` ([`report`]).
pub fn save_from(anchor: &gtk::Widget, message: &MessageDto, attachment: &AttachmentDto) {
    let name = save_name(attachment, message);
    let window = anchor.root().and_downcast::<gtk::Window>();
    let (anchor, attachment) = (anchor.clone(), attachment.clone());
    glib::spawn_future_local(async move {
        let outcome = save(window, &attachment, &name).await;
        report(&anchor, &outcome);
    });
}

/// Open one attachment and say so over `anchor` when nothing could ([`report`]).
pub fn open_from(anchor: &gtk::Widget, attachment: &AttachmentDto) {
    let window = anchor.root().and_downcast::<gtk::Window>();
    let (anchor, attachment) = (anchor.clone(), attachment.clone());
    glib::spawn_future_local(async move {
        let outcome = open(window, &attachment).await;
        report(&anchor, &outcome);
    });
}

/// Says how it went, over `anchor`: "Saved" with Show in Files, or the failure's sentence — as a
/// toast over the nearest `adw::ToastOverlay` around `anchor`, or as an alert where there is none.
pub fn report(anchor: &gtk::Widget, outcome: &Outcome) {
    let shell = Shell::get();
    let say = &shell.say;
    let toasts = anchor
        .ancestor(adw::ToastOverlay::static_type())
        .and_downcast::<adw::ToastOverlay>();
    match (outcome, toasts) {
        (Outcome::Saved(file), Some(toasts)) => {
            let toast = adw::Toast::builder()
                .title(say.get("Saved"))
                .button_label(say.get("Show in Files"))
                .timeout(SAVED_SECONDS)
                .build();
            let (file, window) = (file.clone(), anchor.root().and_downcast::<gtk::Window>());
            toast.connect_button_clicked(move |_| show_in_files(window.clone(), file.clone()));
            toasts.add_toast(toast);
        }
        (Outcome::Failed(sentence), Some(toasts)) => toasts.add_toast(adw::Toast::new(sentence)),
        (Outcome::Failed(sentence), None) => alert(Some(anchor), sentence),
        // Saved with nowhere to say so: the file is where the person put it, and the dialog said
        // where that was.
        (Outcome::Saved(_) | Outcome::Done | Outcome::Dismissed, _) => {}
    }
}

/// `<cache>/opened/<id>`.
pub fn opened_folder(cache_dir: &Path, attachment_id: i64) -> PathBuf {
    cache_dir
        .join(OPENED_FOLDER)
        .join(attachment_id.max(0).to_string())
}

/// Shows `sentence` as an alert over `parent`, where there is no toast to be had. The sentence is
/// the heading: it says what went wrong — a save, a download, an open — on its own.
pub fn alert(parent: Option<&gtk::Widget>, sentence: &str) {
    let shell = Shell::get();
    let dialog = adw::AlertDialog::new(Some(sentence), None);
    dialog.add_response("ok", shell.say.get("OK"));
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.present(parent);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggested_name_is_never_a_path() {
        let mut file = AttachmentDto::new(9, "file");
        file.name = Some("../../etc/passwd".into());
        assert_eq!(suggested_name(&file), "passwd");
        file.name = Some("CON.txt".into());
        assert_eq!(suggested_name(&file), "_CON.txt");
        file.name = None;
        file.mime = Some("image/png".into());
        assert_eq!(suggested_name(&file), "file-9.png");
    }

    #[test]
    fn opened_copies_live_under_the_cache_one_folder_each() {
        assert_eq!(
            opened_folder(Path::new("/c/family-connect"), 42),
            PathBuf::from("/c/family-connect/opened/42")
        );
        assert_eq!(
            opened_folder(Path::new("/c"), -3),
            PathBuf::from("/c/opened/0")
        );
    }
}
