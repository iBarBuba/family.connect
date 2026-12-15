//! Download and Share… for a chat's attachments (#138; the web's part,
//! #187): the shared rule (`fc_text::saving` — what is offered, what the
//! file is called) applied to this tab's attachments and bytes.
//!
//! - Download is an `<a download>` on the original's `blob:` URL
//!   ([`crate::media::download`]): the browser saves it in its downloads
//!   folder, or asks where if its reader has set it to — and its own download
//!   list is the confirmation every desktop client draws for itself.
//! - Share… hands the original to the system's sheet (`navigator.share`),
//!   which is where a phone's Save to Photos and Save to Files are. It is
//!   offered only where the browser can share files, and only once this tab
//!   HOLDS the bytes: `share()` must be called inside the click, and a fetch
//!   in between would let the click expire.

use fc_text::i18n::t;
use fc_text::saving::{self, Facts};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::Blob;
use yew::Callback;

use crate::media::{download, MediaLoader, Variant};
use crate::model::Attachment;

/// What the shared rule reads of an attachment.
pub fn facts(attachment: &Attachment) -> Facts<'_> {
    Facts {
        id: attachment.id,
        kind: &attachment.kind,
        mime: attachment.mime.as_deref(),
        name: attachment.name.as_deref(),
        sticker: attachment.sticker,
        round: attachment.round,
        animation: attachment.animation,
    }
}

/// When a message was sent, in milliseconds since the epoch: its stamp, as
/// the browser reads it — None for one that is not a time.
pub fn sent_at(created_at: &str) -> Option<i64> {
    let ms = js_sys::Date::parse(created_at);
    ms.is_finite().then_some(ms as i64)
}

/// The reader's zone's offset from UTC at `ms`, in minutes east — the
/// browser's own answer, daylight saving included.
fn offset_at(ms: i64) -> i64 {
    let date = js_sys::Date::new(&JsValue::from_f64(ms as f64));
    -(date.get_timezone_offset() as i64)
}

/// What `attachment`, one of `siblings`, is saved as — sent at `sent_at`, or
/// now when there is no telling.
pub fn save_name(attachment: &Attachment, siblings: &[Attachment], sent_at: Option<i64>) -> String {
    let sent = sent_at.unwrap_or_else(|| js_sys::Date::now() as i64);
    let all: Vec<Facts<'_>> = siblings.iter().map(facts).collect();
    saving::save_name(&facts(attachment), &all, sent, offset_at(sent))
}

/// Download: the original under `name` — AT ONCE when this tab has it, so
/// the click that asked is still live (a browser may hold a download
/// started without one); otherwise when it arrives. `failed` gets the
/// sentence for a download that did not.
pub fn download_original(
    loader: &MediaLoader,
    attachment_id: i64,
    name: String,
    failed: Callback<String>,
) {
    if let Some(url) = loader.get(attachment_id, Variant::Original) {
        download(&url, &name);
        return;
    }
    loader.load(
        attachment_id,
        Variant::Original,
        Callback::from(move |url: Option<String>| match url {
            Some(url) => download(&url, &name),
            None => failed.emit(t("The file could not be downloaded.").to_string()),
        }),
    );
}

/// The original's bytes, if this tab holds them: what Share… hands over.
pub fn held_original(loader: &MediaLoader, attachment_id: i64) -> Option<Blob> {
    // `get` first: the same bytes held under an animation's bound, an
    // upload's alias or the outbox become this id's original here.
    loader.get(attachment_id, Variant::Original)?;
    loader.held(attachment_id, Variant::Original)
}

/// The browser's `navigator`, as a value to look methods up on.
fn navigator() -> Option<JsValue> {
    web_sys::window().map(|window| window.navigator().into())
}

fn method(target: &JsValue, name: &str) -> Option<js_sys::Function> {
    js_sys::Reflect::get(target, &JsValue::from_str(name))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()
}

/// `blob` as a file called `name`, of type `mime`.
fn file(blob: &Blob, name: &str, mime: &str) -> Option<web_sys::File> {
    let options = web_sys::FilePropertyBag::new();
    options.set_type(mime);
    web_sys::File::new_with_blob_sequence_and_options(&js_sys::Array::of1(blob), name, &options)
        .ok()
}

/// `{ files: [file] }`.
fn with_file(file: &web_sys::File) -> js_sys::Object {
    let data = js_sys::Object::new();
    let _ = js_sys::Reflect::set(
        &data,
        &JsValue::from_str("files"),
        &js_sys::Array::of1(file),
    );
    data
}

/// Whether this browser can share a file of type `mime`
/// (`navigator.canShare({files})`): most phones', Safari on a Mac, Chrome on
/// Windows — never one with no `share` at all.
pub fn can_share_files(mime: &str) -> bool {
    let Some(navigator) = navigator() else {
        return false;
    };
    let (Some(can_share), Some(_)) = (method(&navigator, "canShare"), method(&navigator, "share"))
    else {
        return false;
    };
    let Some(probe) = Blob::new()
        .ok()
        .and_then(|empty| file(&empty, "probe", mime))
    else {
        return false;
    };
    can_share
        .call1(&navigator, &with_file(&probe))
        .map(|answer| answer.is_truthy())
        .unwrap_or(false)
}

/// Share…: `blob` as a file called `name`, to the system's sheet. Call it
/// INSIDE the click. Dismissing the sheet is no failure; anything else says
/// so through `failed`.
pub fn share(blob: &Blob, name: &str, mime: &str, failed: Callback<String>) {
    let said = || failed.emit(t("Couldn't share that file.").to_string());
    // An attachment that came without a type: whatever its bytes say.
    let mime = if mime.is_empty() {
        blob.type_()
    } else {
        mime.to_string()
    };
    let (Some(navigator), Some(file)) = (navigator(), file(blob, name, &mime)) else {
        said();
        return;
    };
    let Some(share) = method(&navigator, "share") else {
        said();
        return;
    };
    let promise = match share.call1(&navigator, &with_file(&file)) {
        Ok(promise) => promise.dyn_into::<js_sys::Promise>(),
        Err(_) => {
            said();
            return;
        }
    };
    let Ok(promise) = promise else {
        said();
        return;
    };
    spawn_local(async move {
        if let Err(error) = JsFuture::from(promise).await {
            let name = js_sys::Reflect::get(&error, &JsValue::from_str("name"))
                .ok()
                .and_then(|name| name.as_string())
                .unwrap_or_default();
            // The reader closed the sheet: nothing went wrong.
            if name != "AbortError" {
                failed.emit(t("Couldn't share that file.").to_string());
            }
        }
    });
}
