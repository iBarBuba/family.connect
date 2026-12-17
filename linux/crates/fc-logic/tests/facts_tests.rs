//! `FamilyFactsTests`: the family's facts — the list, the add and the removes on their own paths,
//! a fact the server would refuse never sent, the byline in the reader's own date, and one Add from
//! the typed text to a saved fact, with the consent question where it is needed (`facts::save`).

mod common;

use std::cell::{Cell, RefCell};
use std::future::ready;

use fc_core::protocol::{ApiError, AssistantFactDto, error_codes};
use fc_core::testing::{FakeClock, drive};
use fc_core::text::string_catalog::EnglishCatalog;
use fc_logic::date_culture::DateCulture;
use fc_logic::facts::{Agreement, FactsModel, Saved, asks_first, byline, save};
use time::UtcOffset;
use time::macros::{datetime, offset};

use common::server::{Server, api};

const FACTS: &str = "/families/mine/assistant/facts";

fn clock() -> FakeClock {
    FakeClock::at(datetime!(2026-12-14 12:00 UTC))
}

fn fact(id: i64, text: &str, added_by: i64, created_at: Option<&str>) -> AssistantFactDto {
    AssistantFactDto {
        id,
        text: text.to_string(),
        added_by,
        created_at: created_at.map(str::to_string),
    }
}

#[test]
fn the_list_is_read_oldest_first_as_the_server_has_it() {
    let clock = clock();
    let server = Server::new();
    server.on(
        FACTS,
        r#"{"facts": [{"id": 4, "text": "Mia is allergic to peanuts.", "added_by": 7, "created_at": "2026-12-11T09:30:00Z"},
                      {"id": 9, "text": "The gate code is 4711.", "added_by": 11}]}"#,
    );
    let model = FactsModel::new(api(&server, &clock));
    let facts = drive(&clock, model.list()).expect("the list");
    assert_eq!(
        facts,
        [
            fact(
                4,
                "Mia is allergic to peanuts.",
                7,
                Some("2026-12-11T09:30:00Z")
            ),
            fact(9, "The gate code is 4711.", 11, None),
        ]
    );
    assert_eq!(
        server.calls(),
        ["GET /api/v1/families/mine/assistant/facts"]
    );

    // An absent list is none, and a refusal is the refusal.
    let empty = Server::new();
    empty.on(FACTS, "{}");
    let model = FactsModel::new(api(&empty, &clock));
    assert_eq!(drive(&clock, model.list()), Ok(Vec::new()));
    let refused = Server::new();
    refused.on_status(
        FACTS,
        403,
        Some(r#"{"error": {"code": "not_in_family", "message": "no"}}"#),
    );
    let model = FactsModel::new(api(&refused, &clock));
    let error = drive(&clock, model.list()).expect_err("a refusal");
    assert_eq!(error.code, error_codes::NOT_IN_FAMILY);
}

#[test]
fn a_fact_is_sent_as_the_server_will_keep_it() {
    let clock = clock();
    let server = Server::new();
    server.on(
        FACTS,
        r#"{"fact": {"id": 5, "text": "The gate code is 4711.", "added_by": 7}}"#,
    );
    let model = FactsModel::new(api(&server, &clock));
    let added = drive(&clock, model.add("  The gate code is 4711.\r\n")).expect("a fact");
    assert_eq!(added.id, 5);
    assert_eq!(
        server.calls(),
        ["POST /api/v1/families/mine/assistant/facts"]
    );
    assert_eq!(server.bodies(), [r#"{"text":"The gate code is 4711."}"#]);
}

/// Empty, too long by the server's count or holding a character it refuses: never sent, and
/// answered as the `validation` the server would have answered.
#[test]
fn a_fact_the_server_would_refuse_is_never_sent() {
    let clock = clock();
    let server = Server::new();
    let model = FactsModel::new(api(&server, &clock));
    for raw in [
        "  \n ".to_string(),
        "a".repeat(501),
        "bell\u{0007}".to_string(),
    ] {
        let error = drive(&clock, model.add(&raw)).expect_err("refused here");
        assert_eq!(error.code, error_codes::VALIDATION);
    }
    assert!(server.calls().is_empty());
}

#[test]
fn one_fact_is_removed_by_its_id_and_all_of_them_by_the_lists_path() {
    let clock = clock();
    let server = Server::new();
    server
        .on_status("/families/mine/assistant/facts/4", 204, None)
        .on_status(FACTS, 204, None);
    let model = FactsModel::new(api(&server, &clock));
    assert_eq!(drive(&clock, model.remove(4)), Ok(()));
    assert_eq!(drive(&clock, model.remove_all()), Ok(()));
    assert_eq!(
        server.calls(),
        [
            "DELETE /api/v1/families/mine/assistant/facts/4",
            "DELETE /api/v1/families/mine/assistant/facts",
        ]
    );

    // Somebody else removed it first: the refusal comes back for the screen to read the list again.
    let gone = Server::new();
    gone.on_status(
        "/families/mine/assistant/facts/4",
        404,
        Some(r#"{"error": {"code": "fact_not_found", "message": "gone"}}"#),
    );
    let model = FactsModel::new(api(&gone, &clock));
    let error = drive(&clock, model.remove(4)).expect_err("gone");
    assert_eq!(error.code, error_codes::FACT_NOT_FOUND);
}

#[test]
fn the_byline_says_who_and_the_day_in_the_readers_own_date() {
    let say = EnglishCatalog::new();
    let us = DateCulture::named("en-US").expect("en-US");
    let german = DateCulture::named("de-DE").expect("de-DE");
    let utc = UtcOffset::UTC;
    let added = fact(4, "x", 11, Some("2026-12-11T09:30:00Z"));
    assert_eq!(
        byline(&added, 7, Some("Bob"), &say, &us, &utc),
        "Added by Bob · 12/11/2026"
    );
    assert_eq!(
        byline(&added, 7, Some("Bob"), &say, &german, &utc),
        "Added by Bob · 11.12.2026"
    );
    // The reader's own day: late on the 11th in UTC is the 12th in Tokyo.
    let late = fact(4, "x", 7, Some("2026-12-11T20:00:00Z"));
    assert_eq!(
        byline(&late, 7, None, &say, &us, &offset!(+9)),
        "Added by you · 12/12/2026"
    );
    // No time, or one this client cannot read: who, and nothing invented.
    assert_eq!(
        byline(&fact(4, "x", 11, None), 7, None, &say, &us, &utc),
        "Added by a former member"
    );
    assert_eq!(
        byline(
            &fact(4, "x", 11, Some("yesterday")),
            7,
            Some("Bob"),
            &say,
            &us,
            &utc
        ),
        "Added by Bob"
    );
}

#[test]
fn only_a_member_who_has_not_agreed_is_asked_first_and_only_where_somebody_is_named() {
    assert!(asks_first(Some("OpenAI"), None));
    assert!(asks_first(Some("OpenAI"), Some("  ")));
    assert!(!asks_first(Some("OpenAI"), Some("2026-12-01T10:00:00Z")));
    assert!(!asks_first(None, None));
}

fn refusal(code: &str, status: u16) -> ApiError {
    ApiError::new(code, "x", status)
}

/// One press of Add, run to its end: how it was answered, how many questions were asked and how
/// many requests sent.
struct Press {
    saved: Saved,
    asked: usize,
    sent: usize,
}

fn press(
    first: bool,
    agreements: &[Agreement],
    answers: &[Result<AssistantFactDto, ApiError>],
) -> Press {
    let clock = clock();
    let say = EnglishCatalog::new();
    let asked = Cell::new(0usize);
    let sent = Cell::new(0usize);
    let agreements = RefCell::new(agreements.to_vec());
    let answers = RefCell::new(answers.to_vec());
    let saved = drive(
        &clock,
        save(
            || first,
            || {
                asked.set(asked.get() + 1);
                ready(agreements.borrow_mut().remove(0))
            },
            || {
                sent.set(sent.get() + 1);
                ready(answers.borrow_mut().remove(0))
            },
            &say,
        ),
    );
    Press {
        saved,
        asked: asked.get(),
        sent: sent.get(),
    }
}

#[test]
fn a_member_who_has_agreed_saves_with_no_question() {
    let kept = fact(5, "The gate code is 4711.", 7, None);
    let done = press(false, &[], &[Ok(kept.clone())]);
    assert_eq!(done.saved, Saved::Fact(kept));
    assert_eq!((done.asked, done.sent), (0, 1));
}

#[test]
fn a_member_who_has_not_agreed_is_asked_first_and_not_now_sends_nothing() {
    let kept = fact(5, "The gate code is 4711.", 7, None);
    let agreed = press(true, &[Agreement::Agreed], &[Ok(kept.clone())]);
    assert_eq!(agreed.saved, Saved::Fact(kept));
    assert_eq!((agreed.asked, agreed.sent), (1, 1));

    // Not Now: nothing went anywhere, and there is nothing to say — the words stay as they were.
    let declined = press(true, &[Agreement::NotNow], &[]);
    assert_eq!(declined.saved, Saved::Declined);
    assert_eq!((declined.asked, declined.sent), (1, 0));
}

/// A yes the server would not keep, and a server that names nobody to agree to, are SAID — Add that
/// does nothing at all would look broken.
#[test]
fn an_answer_that_did_not_stick_is_said_and_nothing_is_sent() {
    let not_saved = press(true, &[Agreement::NotSaved], &[]);
    assert_eq!(
        not_saved.saved,
        Saved::Problem("Couldn't save your answer. Try again.".to_string())
    );
    assert_eq!(not_saved.sent, 0);
    let nobody = press(
        false,
        &[Agreement::NobodyNamed],
        &[Err(refusal(error_codes::ASSISTANT_CONSENT_REQUIRED, 403))],
    );
    assert_eq!(
        nobody.saved,
        Saved::Problem("The server refused it.".to_string())
    );
    assert_eq!((nobody.asked, nobody.sent), (1, 1));
}

/// The server's own "agree first" — a consent withdrawn on another device — asks once, then sends
/// again once; a second refusal after a yes is a failure, never a loop.
#[test]
fn the_servers_own_agree_first_asks_once_and_sends_once_more() {
    let kept = fact(5, "The gate code is 4711.", 7, None);
    let consent = || Err(refusal(error_codes::ASSISTANT_CONSENT_REQUIRED, 403));
    let again = press(false, &[Agreement::Agreed], &[consent(), Ok(kept.clone())]);
    assert_eq!(again.saved, Saved::Fact(kept));
    assert_eq!((again.asked, again.sent), (1, 2));

    let twice = press(false, &[Agreement::Agreed], &[consent(), consent()]);
    assert_eq!(
        twice.saved,
        Saved::Problem("The server refused it.".to_string())
    );
    assert_eq!((twice.asked, twice.sent), (1, 2));

    // Asked first and refused anyway: not asked a second time.
    let asked_already = press(true, &[Agreement::Agreed], &[consent()]);
    assert_eq!(
        asked_already.saved,
        Saved::Problem("The server refused it.".to_string())
    );
    assert_eq!((asked_already.asked, asked_already.sent), (1, 1));
}

#[test]
fn every_other_refusal_is_said_under_the_words() {
    for (error, words) in [
        (
            refusal(error_codes::FACTS_FULL, 409),
            "The family has as many facts as this server keeps. Remove one to make room.",
        ),
        (
            refusal(error_codes::FACTS_ALLOWANCE_USED, 403),
            "This family has used its allowance of facts. Remove one to make room.",
        ),
        (
            refusal(error_codes::NOT_FAMILY_OWNER, 403),
            "Only the family owner can add facts now.",
        ),
        (
            refusal(error_codes::VALIDATION, 400),
            "A fact can't be empty, and can be at most 500 characters.",
        ),
        (
            ApiError::transport("reset"),
            "Can't reach the server. Try again.",
        ),
    ] {
        let done = press(false, &[], &[Err(error)]);
        assert_eq!(done.saved, Saved::Problem(words.to_string()));
    }
}

/// While a change to the owner's instructions or the facts' settings is on its way, the screen is
/// drawn as the server will leave the family: the instructions REPLACED (`""` clears them), the
/// switch and who may add set — each tied to no other setting, and left alone when absent.
#[test]
fn a_change_on_its_way_is_drawn_as_the_server_will_apply_it() {
    use fc_core::protocol::{FamilyDto, FamilyPatch};
    use fc_logic::family::FamilyModel;

    let held = FamilyDto {
        ai_vision: true,
        ai_instructions: Some("Answer briefly.".to_string()),
        ai_facts: true,
        ai_facts_editors: Some("members".to_string()),
        ..FamilyDto::new(3, "The Smiths")
    };
    let cleared = FamilyModel::as_applied(
        &held,
        &FamilyPatch {
            ai_instructions: Some(String::new()),
            ..FamilyPatch::default()
        },
    );
    assert_eq!(cleared.ai_instructions.as_deref(), Some(""));
    assert!(cleared.ai_facts);
    assert_eq!(cleared.ai_facts_editors.as_deref(), Some("members"));

    let switched = FamilyModel::as_applied(
        &held,
        &FamilyPatch {
            ai_facts: Some(false),
            ai_facts_editors: Some("owner".to_string()),
            ..FamilyPatch::default()
        },
    );
    assert!(!switched.ai_facts);
    assert_eq!(switched.ai_facts_editors.as_deref(), Some("owner"));
    assert_eq!(switched.ai_instructions.as_deref(), Some("Answer briefly."));

    // Vision going off takes the two photo switches with it, and nothing of the assistant's own.
    let blind = FamilyModel::as_applied(
        &held,
        &FamilyPatch {
            ai_vision: Some(false),
            ..FamilyPatch::default()
        },
    );
    assert!(blind.ai_facts);
    assert_eq!(blind.ai_instructions.as_deref(), Some("Answer briefly."));
    assert_eq!(
        FamilyModel::as_applied(&held, &FamilyPatch::default()),
        held
    );
}
