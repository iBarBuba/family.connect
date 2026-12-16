//! The owner's settings for the assistant (the Mac's `FamilyAssistantSettings` and
//! `GreetingPlacesSection`; Windows' `DrawAssistant`): the language it answers in, how much of the
//! chat it is shown, whether it may be shown photographs — and the two switches that ride on that —
//! whether members may ask for the text of each other's recordings, whether it may look things up,
//! the daily greeting, the places whose weather the greeting mentions — and the family's own
//! assistant (docs/protocol.md, "The family's own assistant"): the owner's instructions, whether
//! the family's facts go with a question, and who may add them. Owner endpoints on the server
//! (`PATCH /families/mine`); the dialog draws these for the owner alone.
//!
//! WHAT IS DRAWN IS WHAT THE SERVER WILL HOLD: while a change is on its way the switches show the
//! family as that change will leave it (`FamilyModel::as_applied` — turning photos off turns the
//! two that ride on them off in the same write) and hold still, one change at a time. A switch the
//! server cannot honour is drawn off and insensitive with the reason under it; one that would name
//! nobody (photos on a server that cannot see, lookups with no providers) is not drawn at all.

use std::rc::Rc;

use adw::prelude::*;
use fc_core::protocol::{FamilyDto, FamilyPatch};
use fc_core::text::string_catalog::StringCatalog;
use fc_core::text::{family_facts, house_rules};
use fc_logic::app_session::SessionState;
use fc_logic::assistant_consent;
use fc_logic::family::FamilyModel;
use fc_logic::{greeting_weather, lookups};
use fc_text::account::LANGUAGES;
use fc_text::assistant_pictures::MAX_PER_QUESTION;
use fc_text::facts::{self as fact_rules, EVERY_MEMBER, OWNER_ONLY};

use super::FamilyDialog;
use crate::settings::ui;
use crate::shell::{Connection, Shell};

/// The groups, in the Mac's order; empty where the server has no assistant.
pub fn groups(
    family: &Rc<FamilyDialog>,
    connection: &Rc<Connection>,
    state: &SessionState,
) -> Vec<adw::PreferencesGroup> {
    let (Some(assistant), Some(held)) = (state.assistant.as_ref(), state.family.as_ref()) else {
        return Vec::new();
    };
    let shell = Shell::get();
    let say: &dyn StringCatalog = shell.say.as_ref();
    let pending = family.assistant_pending.borrow().clone();
    let idle = pending.is_none();
    let shown = match &pending {
        Some(patch) => FamilyModel::as_applied(held, patch),
        None => held.clone(),
    };
    let token = if assistant.mention.is_empty() {
        "@ai".to_string()
    } else {
        assistant.mention.clone()
    };
    let switch = |title: &str, on: bool, sensitive: bool, patch: fn(bool) -> FamilyPatch| {
        let row = adw::SwitchRow::builder()
            .title(title)
            .active(on)
            .sensitive(idle && sensitive)
            .build();
        let (weak, connection) = (Rc::downgrade(family), Rc::clone(connection));
        row.connect_active_notify(move |row| {
            if let Some(family) = weak.upgrade() {
                family.change_assistant(&connection, patch(row.is_active()));
            }
        });
        row
    };
    let mut groups = Vec::new();

    // ---- the language ------------------------------------------------------------------------
    let language = adw::PreferencesGroup::builder()
        .title(say.get("Assistant language"))
        .build();
    let mut names = vec![say.get("Not set").to_string()];
    names.extend(LANGUAGES.iter().map(|(_, name)| (*name).to_string()));
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let answers = adw::ComboRow::builder()
        .title(say.get("Answers in"))
        .model(&gtk::StringList::new(&names))
        .sensitive(idle)
        .build();
    let at = shown
        .language
        .as_deref()
        .and_then(|tag| {
            LANGUAGES
                .iter()
                .position(|(known, _)| known.eq_ignore_ascii_case(tag))
        })
        .map_or(0, |at| at + 1);
    answers.set_selected(u32::try_from(at).unwrap_or(0));
    {
        let (weak, connection) = (Rc::downgrade(family), Rc::clone(connection));
        answers.connect_selected_notify(move |row| {
            let chosen = usize::try_from(row.selected())
                .ok()
                .and_then(|at| at.checked_sub(1))
                .and_then(|at| LANGUAGES.get(at))
                .map(|(tag, _)| (*tag).to_string());
            let patch = match chosen {
                Some(tag) => FamilyPatch {
                    language: Some(tag),
                    ..FamilyPatch::default()
                },
                // "Not set" is a real choice and not English: it clears the family's language.
                None => FamilyPatch {
                    clears_language: true,
                    ..FamilyPatch::default()
                },
            };
            if let Some(family) = weak.upgrade() {
                family.change_assistant(&connection, patch);
            }
        });
    }
    language.add(&answers);
    language.add(&ui::footnote(&say.format(
        "The language %@ answers in when it is asked in the family chat or a group. It is not this app's language — that follows the device. With none chosen, it answers in the language of whoever asked.",
        &[&token],
    )));
    groups.push(language);

    // ---- what it is shown ----------------------------------------------------------------------
    let history = adw::PreferencesGroup::builder()
        .title(say.get("Assistant"))
        .build();
    history.add(&switch(
        say.get("Sees recent history"),
        shown.ai_history,
        true,
        |on| FamilyPatch {
            ai_history: Some(on),
            ..FamilyPatch::default()
        },
    ));
    history.add(&ui::footnote(&say.format(
        "With this on, mentioning %@ in the family chat or a group sends the last month of that chat to the assistant, so it can answer questions about what was said earlier. With it off, only the message that mentions it is sent.",
        &[&token],
    )));
    groups.push(history);

    // ---- pictures ------------------------------------------------------------------------------
    let pictures = adw::PreferencesGroup::builder()
        .title(say.get("Pictures"))
        .build();
    // ABSENT on a server that cannot see: a switch that could never do anything would promise that
    // photographs are one click from leaving.
    if assistant.vision {
        pictures.add(&switch(
            say.get("Can be shown photos"),
            shown.ai_vision,
            true,
            |on| FamilyPatch {
                ai_vision: Some(on),
                ..FamilyPatch::default()
            },
        ));
        pictures.add(&ui::footnote(&say.format(
            "With this on, a photo is sent to the model your server is set up to use when a member attaches it to a question in their own chat with the assistant, attaches it to an %@ message in the family chat or a group, or replies to a photo with %@ — never a photo the assistant was not pointed at, never from an earlier message unless Recent photos is on, and never a video, file or place. With it off, no photo is ever sent.",
            &[&token, &token],
        )));
    }
    // The two that ride on vision: present, and inert-but-explained until it is on.
    let pictures_on = assistant.vision && shown.ai_vision;
    let max = MAX_PER_QUESTION as i64;
    pictures.add(&switch(
        say.get("Recent photos"),
        shown.ai_history_photos,
        pictures_on && FamilyModel::may_turn_on("ai_history_photos", &shown),
        |on| FamilyPatch {
            ai_history_photos: Some(on),
            ..FamilyPatch::default()
        },
    ));
    pictures.add(&ui::footnote(&with_note(
        say.format(
            "With this on, whenever anyone mentions %@ in the family chat or a group, the most recent photos in that chat — up to %lld, from anyone, that nobody pointed the assistant at — also go to the model your server is set up to use, after any photo on the message itself or on the one it replies to. Nearly every mention then sends pictures, which costs more. It is off unless you turn it on.",
            &[&token, &max],
        ),
        house_rules::pictures_note(
            assistant.vision,
            shown.ai_vision,
            shown.ai_history,
            say.get("While Sees recent history is off this does nothing: the chat's history isn't sent, so no photo from it is either."),
            say,
        ),
    )));
    pictures.add(&switch(
        say.get("Member faces"),
        shown.ai_faces,
        pictures_on && FamilyModel::may_turn_on("ai_faces", &shown),
        |on| FamilyPatch {
            ai_faces: Some(on),
            ..FamilyPatch::default()
        },
    ));
    pictures.add(&ui::footnote(&with_note(
        say.format(
            "With this on, whenever anyone mentions %@ in the family chat or a group, the profile pictures of the members named in that chat's recent history — up to %lld — also go to the model your server is set up to use, so it can tell who is who. They are the pictures members chose for themselves, not photos anyone attached; never a member who has left, and never anyone outside this family. Most mentions then send pictures, which costs more. It is off unless you turn it on; with it off, no face is ever sent.",
            &[&token, &max],
        ),
        house_rules::pictures_note(
            assistant.vision,
            shown.ai_vision,
            shown.ai_history,
            say.get("While Sees recent history is off this does nothing: no names are sent, so no faces are either."),
            say,
        ),
    )));
    groups.push(pictures);

    // ---- recordings as text ----------------------------------------------------------------------
    // It names who receives the sound, so only where the server names a processor.
    if let Some(processor) = assistant
        .processor
        .as_deref()
        .filter(|processor| assistant_consent::is_available(Some(processor)))
    {
        let recordings = adw::PreferencesGroup::new();
        recordings.add(&switch(
            say.get("Voice and video as text"),
            shown.ai_transcripts,
            assistant.transcribe,
            |on| FamilyPatch {
                ai_transcripts: Some(on),
                ..FamilyPatch::default()
            },
        ));
        recordings.add(&ui::footnote(&with_note(
            say.format(
                "With this on, members can ask for the text of other members' voice notes, audio and videos in the family chat, and that recording's sound is then sent to %@. It is sent only when someone asks, and only if the member who sent it has agreed to the assistant. Everyone can get the text of their own recordings without this. It is off unless you turn it on.",
                &[&processor],
            ),
            (!assistant.transcribe).then(|| {
                say.get("Not available here: this server can't turn recordings into text.")
                    .to_string()
            }),
        )));
        groups.push(recordings);
    }

    // ---- looking things up -------------------------------------------------------------------------
    // Only where the server names its providers: the footnote has to name who receives a query.
    if let Some(providers) =
        lookups::providers(Some(assistant)).filter(|_| lookups::offered(Some(assistant)))
    {
        let looking = adw::PreferencesGroup::builder()
            .title(say.get("Looking things up"))
            .build();
        looking.add(&switch(
            say.get("Can look things up"),
            shown.ai_lookups,
            true,
            |on| FamilyPatch {
                ai_lookups: Some(on),
                ..FamilyPatch::default()
            },
        ));
        looking.add(&ui::footnote(&lookups::switch_footnote(&providers, say)));
        groups.push(looking);
    }

    // ---- the daily greeting ---------------------------------------------------------------------
    let greeting = adw::PreferencesGroup::builder()
        .title(say.get("Daily greeting"))
        .build();
    greeting.add(&switch(
        say.get("Good morning message"),
        shown.ai_greeting,
        state.greetings_enabled,
        |on| FamilyPatch {
            ai_greeting: Some(on),
            ..FamilyPatch::default()
        },
    ));
    greeting.add(&ui::footnote(&with_note(
        say.get("With this on, the assistant posts one short good-morning message into the family chat each day, mentioning the star signs of the birthdays your family has set. It never sends anyone's name or birth date, only the signs; it makes no claims about the date; and it never sounds a notification — it is simply there when you next open the chat.")
            .to_string(),
        (!state.greetings_enabled).then(|| {
            say.get("Not available here: this server doesn't post daily greetings.")
                .to_string()
        }),
    )));
    groups.push(greeting);

    if greeting_weather::shown(state) {
        groups.push(places(family, connection, held, idle));
    }

    // ---- the family's own assistant -------------------------------------------------------------
    // Each drawn only where the server says it offers it.
    if assistant.instructions {
        groups.push(instructions(family, connection, &shown, idle));
    }
    if assistant.facts {
        let facts = adw::PreferencesGroup::builder()
            .title(say.get("Facts for the assistant"))
            .build();
        facts.add(&switch(
            say.get("Use the family's facts"),
            shown.ai_facts,
            true,
            |on| FamilyPatch {
                ai_facts: Some(on),
                ..FamilyPatch::default()
            },
        ));
        // Who may add: anything but "members" is the owner alone (`family_facts::editors`).
        let editors = adw::ComboRow::builder()
            .title(say.get("Who can add facts"))
            .model(&gtk::StringList::new(&[
                say.get("Only me"),
                say.get("Every member"),
            ]))
            .sensitive(idle)
            .build();
        editors.set_selected(u32::from(
            family_facts::editors(Some(&shown)) == EVERY_MEMBER,
        ));
        {
            let (weak, connection) = (Rc::downgrade(family), Rc::clone(connection));
            editors.connect_selected_notify(move |row| {
                let chosen = if row.selected() == 1 {
                    EVERY_MEMBER
                } else {
                    OWNER_ONLY
                };
                if let Some(family) = weak.upgrade() {
                    family.change_assistant(
                        &connection,
                        FamilyPatch {
                            ai_facts_editors: Some(chosen.to_string()),
                            ..FamilyPatch::default()
                        },
                    );
                }
            });
        }
        facts.add(&editors);
        facts.add(&ui::footnote(say.get(
            "With this on, each fact is sent, when it is saved, to the service your server uses to find the facts that match a question, and the few facts closest to each question then go to the assistant with it. With it off, the facts are kept and none of them is sent. It is off unless you turn it on. Whoever added a fact can always remove it, and you can remove any.",
        )));
        groups.push(facts);
    }
    groups
}

/// The owner's instructions field (see [`instructions`]): made once per dialog and moved into each
/// redraw, so what is typed, the caret and an undo outlive it.
#[derive(Debug)]
pub struct InstructionsField {
    body: gtk::Box,
    text: gtk::TextView,
    counter: gtk::Label,
    save: gtk::Button,
    problem: gtk::Label,
}

/// "Instructions for the assistant": a field of at most 2 000 characters with a counter, saved when
/// it is left or with Save — whichever comes first; the other finds nothing left to send — and sent
/// whole, an empty field clearing them. The field shows the server's text unless the owner is
/// writing: what they typed is never overwritten by a redraw.
fn instructions(
    family: &Rc<FamilyDialog>,
    connection: &Rc<Connection>,
    shown: &FamilyDto,
    idle: bool,
) -> adw::PreferencesGroup {
    let shell = Shell::get();
    let say: &dyn StringCatalog = shell.say.as_ref();
    let field = family.instructions_field(connection);
    if family.instructions_family.replace(Some(shown.id)) != Some(shown.id) {
        // Another family shown: the last one's unsaved words and refusal are not this one's.
        family.instructions_draft.borrow_mut().take();
        family.instructions_refusal.borrow_mut().take();
    }
    let group = adw::PreferencesGroup::builder()
        .title(say.get("Instructions for the assistant"))
        .build();
    group.add_css_class("fc-instructions");
    // Out of the last redraw's group, into this one — keeping the focus where the owner was typing.
    let focused = field.text.has_focus();
    if let Some(parent) = field.body.parent().and_downcast::<gtk::Box>() {
        parent.remove(&field.body);
    }
    // Set only when it differs, so the caret stays where it is.
    let draft = family.instructions_draft.borrow().clone();
    let text = draft.unwrap_or_else(|| family_facts::instructions(Some(shown)).to_string());
    if super::facts::buffer_text(&field.text) != text {
        field.text.buffer().set_text(&text);
    }
    group.add(&field.body);
    group.add(&ui::footnote(say.get(
        "What the assistant should be in this family — its tone, what it is for, what it should not do. They go with every question asked in this family, and everyone in the family can read them.",
    )));
    family.draw_instructions_state(idle);
    if focused {
        field.text.grab_focus();
    }
    group
}

/// "Weather in the greeting": up to three place names, saved on Enter, on leaving a field, on a
/// removal and when the dialog closes — the whole list, which REPLACES the stored one; what is
/// drawn after is the list the server kept.
fn places(
    family: &Rc<FamilyDialog>,
    connection: &Rc<Connection>,
    held: &FamilyDto,
    idle: bool,
) -> adw::PreferencesGroup {
    let shell = Shell::get();
    let say: &dyn StringCatalog = shell.say.as_ref();
    family
        .places
        .borrow_mut()
        .sync(&greeting_weather::saved(Some(held)));
    let editable = greeting_weather::editable(idle || family.saving_places.get());
    let group = adw::PreferencesGroup::builder()
        .title(say.get("Weather in the greeting"))
        .build();
    let fields: Vec<String> = family.places.borrow().fields().to_vec();
    for (index, text) in fields.iter().enumerate() {
        let at = isize::try_from(index).unwrap_or(-1);
        let row = adw::EntryRow::builder()
            .title(say.get("City or town"))
            .text(text)
            .sensitive(editable)
            .show_apply_button(false)
            .build();
        {
            let weak = Rc::downgrade(family);
            row.connect_changed(move |row| {
                let Some(family) = weak.upgrade() else {
                    return;
                };
                let typed = row.text().to_string();
                let kept = family.places.borrow_mut().set(at, &typed);
                if kept != typed {
                    // A rule the name must keep (`greeting_places::typed`): the field says it at once.
                    row.set_text(&kept);
                    row.set_position(-1);
                }
            });
        }
        {
            let (weak, connection) = (Rc::downgrade(family), Rc::clone(connection));
            row.connect_entry_activated(move |_| {
                if let Some(family) = weak.upgrade() {
                    family.save_places(&connection);
                }
            });
        }
        {
            let focus = gtk::EventControllerFocus::new();
            let (weak, connection) = (Rc::downgrade(family), Rc::clone(connection));
            focus.connect_leave(move |_| {
                if let Some(family) = weak.upgrade() {
                    family.save_places(&connection);
                }
            });
            row.add_controller(focus);
        }
        let remove = gtk::Button::builder()
            .icon_name("list-remove-symbolic")
            .valign(gtk::Align::Center)
            .css_classes(["flat"])
            .tooltip_text(say.get("Remove place"))
            .sensitive(editable)
            .build();
        remove.update_property(&[gtk::accessible::Property::Label(say.get("Remove place"))]);
        {
            let (weak, connection) = (Rc::downgrade(family), Rc::clone(connection));
            remove.connect_clicked(move |_| {
                if let Some(family) = weak.upgrade() {
                    family.places.borrow_mut().remove(at);
                    family.save_places(&connection);
                }
            });
        }
        row.add_suffix(&remove);
        group.add(&row);
    }
    if family.places.borrow().can_add() {
        let weak = Rc::downgrade(family);
        let add = ui::button_row(say.get("Add place"), false, move || {
            if let Some(family) = weak.upgrade() {
                family.places.borrow_mut().add();
                family.rebuild();
            }
        });
        add.set_sensitive(editable);
        group.add(&add);
    } else {
        group.add(&ui::footnote(say.get("Up to 3 places.")));
    }
    group.add(&ui::footnote(say.get(
        "The daily greeting will also mention today's weather in these places. Only the place names are sent to Open-Meteo to fetch the forecast. Nothing else is sent.",
    )));
    group
}

/// A switch's footnote with its reason after it, where it has one.
fn with_note(text: String, note: Option<String>) -> String {
    match note {
        Some(note) => format!("{text}\n\n{note}"),
        None => text,
    }
}

impl FamilyDialog {
    /// The instructions field, made the first time it is drawn.
    fn instructions_field(self: &Rc<Self>, connection: &Rc<Connection>) -> Rc<InstructionsField> {
        if let Some(field) = self.instructions.borrow().as_ref() {
            return Rc::clone(field);
        }
        let shell = Shell::get();
        let say: &dyn StringCatalog = shell.say.as_ref();
        let text = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(8)
            .right_margin(8)
            .accepts_tab(false)
            .height_request(120)
            .build();
        text.update_property(&[gtk::accessible::Property::Label(
            say.get("How the assistant should answer in this family"),
        )]);
        text.set_tooltip_text(Some(
            say.get("How the assistant should answer in this family"),
        ));
        let frame = gtk::Frame::new(None);
        frame.set_child(Some(&text));
        frame.add_css_class("view");
        let counter = super::facts::counter_label();
        counter.set_hexpand(true);
        counter.set_valign(gtk::Align::Center);
        let save = gtk::Button::builder()
            .label(say.get("Save"))
            .valign(gtk::Align::Center)
            .build();
        save.add_css_class("fc-save-instructions");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.set_margin_top(6);
        row.append(&counter);
        row.append(&save);
        let problem = ui::problem_label();
        problem.set_margin_top(6);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&frame);
        body.append(&row);
        body.append(&problem);
        let field = Rc::new(InstructionsField {
            body,
            text,
            counter,
            save,
            problem,
        });
        {
            let weak = Rc::downgrade(self);
            field.text.buffer().connect_changed(move |_| {
                if let Some(family) = weak.upgrade() {
                    family.instructions_typed();
                }
            });
        }
        {
            let focus = gtk::EventControllerFocus::new();
            let (weak, connection) = (Rc::downgrade(self), Rc::clone(connection));
            focus.connect_leave(move |_| {
                if let Some(family) = weak.upgrade() {
                    family.save_instructions(&connection);
                }
            });
            field.text.add_controller(focus);
        }
        {
            let (weak, connection) = (Rc::downgrade(self), Rc::clone(connection));
            field.save.connect_clicked(move |_| {
                if let Some(family) = weak.upgrade() {
                    family.save_instructions(&connection);
                }
            });
        }
        *self.instructions.borrow_mut() = Some(Rc::clone(&field));
        field
    }

    /// The counter, Save, and the one line under the field: the typed text's own problem, else a
    /// save's refusal.
    fn draw_instructions_state(&self, idle: bool) {
        let Some(field) = self.instructions.borrow().clone() else {
            return;
        };
        let Some(connection) = Shell::get().connection() else {
            return;
        };
        let shell = Shell::get();
        let say: &dyn StringCatalog = shell.say.as_ref();
        let state = connection.session.state();
        let stored = family_facts::instructions(state.family.as_ref());
        let typed = super::facts::buffer_text(&field.text);
        super::facts::draw_counter(
            &field.counter,
            &typed,
            fact_rules::MAX_INSTRUCTIONS_CHARS,
            say,
        );
        field.save.set_sensitive(
            idle && !self.saving_instructions.get()
                && fact_rules::can_save_instructions(&typed, stored),
        );
        let sentence = family_facts::problem(&typed, true, say)
            .or_else(|| self.instructions_refusal.borrow().clone());
        ui::show_problem(&field.problem, sentence.as_deref().unwrap_or(""));
    }

    /// A keystroke in the instructions: a draft while it differs from the server's text, and the
    /// server's again once it does not.
    fn instructions_typed(&self) {
        if self.drawing.get() {
            return;
        }
        let Some(field) = self.instructions.borrow().clone() else {
            return;
        };
        let Some(connection) = Shell::get().connection() else {
            return;
        };
        let state = connection.session.state();
        let stored = family_facts::instructions(state.family.as_ref()).to_string();
        let typed = super::facts::buffer_text(&field.text);
        if typed == stored {
            self.instructions_draft.borrow_mut().take();
        } else if self.instructions_draft.borrow().as_deref() != Some(typed.as_str()) {
            *self.instructions_draft.borrow_mut() = Some(typed);
            // Written again: the last refusal was about other words.
            self.instructions_refusal.borrow_mut().take();
        }
        self.draw_instructions_state(self.assistant_pending.borrow().is_none());
    }

    /// Sends the instructions, whole and normalised as the server keeps them — `""` clears them —
    /// when they differ from what it holds and it would keep them. One family change at a time, as
    /// for every switch; the field stays editable, and what is typed meanwhile is sent when it is
    /// next left. Never logged: the instructions are the owner's words.
    pub(super) fn save_instructions(self: &Rc<Self>, connection: &Rc<Connection>) {
        if self.drawing.get() {
            return;
        }
        let Some(field) = self.instructions.borrow().clone() else {
            return;
        };
        let Some(held) = connection.session.state().family else {
            return;
        };
        let stored = family_facts::instructions(Some(&held)).to_string();
        let typed = super::facts::buffer_text(&field.text);
        // Words typed for one family are never sent as another's.
        if self.saving_instructions.get()
            || self.assistant_pending.borrow().is_some()
            || self.instructions_family.get() != Some(held.id)
            || !fact_rules::can_save_instructions(&typed, &stored)
        {
            self.draw_instructions_state(self.assistant_pending.borrow().is_none());
            return;
        }
        let sent = fact_rules::normalize(&typed);
        let patch = FamilyPatch {
            ai_instructions: Some(sent.clone()),
            ..FamilyPatch::default()
        };
        self.saving_instructions.set(true);
        self.instructions_refusal.borrow_mut().take();
        *self.assistant_pending.borrow_mut() = Some(patch.clone());
        self.redraw_soon();
        let (weak, connection) = (Rc::downgrade(self), Rc::clone(connection));
        ui::spawn(async move {
            let answer = super::family_model(&connection).change(&held, &patch).await;
            if let Err(error) = connection.session.refresh_family().await {
                crate::fc_warn!(
                    "family: the cache refused ({})",
                    crate::services::log::store_error(&error)
                );
            }
            let Some(me) = weak.upgrade() else {
                return;
            };
            me.saving_instructions.set(false);
            me.assistant_pending.borrow_mut().take();
            match answer {
                Ok(_) => {
                    crate::fc_info!("family: instructions saved");
                    // Saved: the field shows what the server kept — unless more was typed while it
                    // was on its way.
                    let now = me
                        .instructions
                        .borrow()
                        .as_ref()
                        .map(|field| super::facts::buffer_text(&field.text));
                    if now.is_some_and(|now| fact_rules::normalize(&now) == sent) {
                        me.instructions_draft.borrow_mut().take();
                    }
                }
                Err(error) => {
                    crate::fc_info!("family: instructions refused ({})", error.code);
                    let say = Shell::get().say.clone();
                    *me.instructions_refusal.borrow_mut() =
                        Some(family_facts::instructions_failure(&error, say.as_ref()));
                }
            }
            me.rebuild();
        });
    }

    /// One change to the assistant's settings: drawn as the server will apply it while it is on its
    /// way, every control held still, then the family read back and drawn as the server holds it.
    /// A refusal is said (`house_rules::assistant_failure`). One at a time: a change while another
    /// is on its way is dropped and the controls snap back to the truth.
    pub(super) fn change_assistant(
        self: &Rc<Self>,
        connection: &Rc<Connection>,
        patch: FamilyPatch,
    ) {
        if self.assistant_pending.borrow().is_some() || self.drawing.get() {
            return;
        }
        let Some(held) = connection.session.state().family else {
            return;
        };
        *self.assistant_pending.borrow_mut() = Some(patch.clone());
        self.redraw_soon();
        let (weak, connection) = (Rc::downgrade(self), Rc::clone(connection));
        ui::spawn(async move {
            let answer = super::family_model(&connection).change(&held, &patch).await;
            if let Err(error) = &answer {
                crate::fc_info!("family: assistant change refused ({})", error.code);
            }
            if let Err(error) = connection.session.refresh_family().await {
                crate::fc_warn!(
                    "family: the cache refused ({})",
                    crate::services::log::store_error(&error)
                );
            }
            if let Some(me) = weak.upgrade() {
                me.assistant_pending.borrow_mut().take();
                if let Err(error) = answer {
                    let say = Shell::get().say.clone();
                    ui::toast(
                        &me.toasts,
                        &house_rules::assistant_failure(&error.code, say.as_ref()),
                    );
                }
                me.rebuild();
            }
        });
    }

    /// Sends the greeting's places when they ask for something new — and only then; what the
    /// server KEPT is what the fields become (`PlacesDraft::adopt`). Never logged: a place name is
    /// the owner's words.
    pub(super) fn save_places(self: &Rc<Self>, connection: &Rc<Connection>) {
        if self.drawing.get() {
            return;
        }
        if self.assistant_pending.borrow().is_some() || self.saving_places.get() {
            return;
        }
        let Some(held) = connection.session.state().family else {
            return;
        };
        let Some(request) = self.places.borrow().pending() else {
            self.redraw_soon();
            return;
        };
        let patch = FamilyPatch {
            greeting_places: Some(request.clone()),
            ..FamilyPatch::default()
        };
        self.saving_places.set(true);
        *self.assistant_pending.borrow_mut() = Some(patch.clone());
        let (weak, connection) = (Rc::downgrade(self), Rc::clone(connection));
        ui::spawn(async move {
            let answer = super::family_model(&connection).change(&held, &patch).await;
            if let Err(error) = connection.session.refresh_family().await {
                crate::fc_warn!(
                    "family: the cache refused ({})",
                    crate::services::log::store_error(&error)
                );
            }
            let Some(me) = weak.upgrade() else {
                return;
            };
            me.saving_places.set(false);
            me.assistant_pending.borrow_mut().take();
            match answer {
                Ok(family) => {
                    me.places
                        .borrow_mut()
                        .adopt(&request, &greeting_weather::saved(Some(&family)));
                    crate::fc_info!("family: greeting places saved");
                }
                Err(error) => {
                    crate::fc_info!("family: greeting places refused ({})", error.code);
                    let say = Shell::get().say.clone();
                    ui::toast(
                        &me.toasts,
                        &house_rules::assistant_failure(&error.code, say.as_ref()),
                    );
                }
            }
            me.rebuild();
        });
    }

    /// A redraw after the handler that asked for it has returned — a control is never torn down
    /// from inside its own signal.
    fn redraw_soon(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        glib::idle_add_local_once(move || {
            if let Some(me) = weak.upgrade() {
                me.rebuild();
            }
        });
    }
}
