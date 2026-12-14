//! `FamilyFactsTests`: the family's own assistant in this port's words (`text::family_facts`) —
//! a typed text's problem, the counter, the family's two settings as read, who added a fact, and
//! each refusal. The rules underneath are `fc_text::facts`' and tested there.

use std::rc::Rc;

use fc_core::protocol::{ApiError, FamilyDto, error_codes};
use fc_core::text::catalogues::JsonCatalog;
use fc_core::text::family_facts::{
    added_by, counter, counter_name, editors, failure, failure_words, instructions,
    instructions_failure, problem, refused,
};
use fc_core::text::plurals::PluralTables;
use fc_core::text::string_catalog::EnglishCatalog;
use fc_text::facts::{
    Action, EVERY_MEMBER, Failure, MAX_FACT_CHARS, MAX_INSTRUCTIONS_CHARS, OWNER_ONLY,
};

fn refusal(code: &str, status: u16) -> ApiError {
    ApiError::new(code, "x", status)
}

fn said(failure: Failure) -> String {
    match failure {
        Failure::Message(words) => words,
        other => panic!("not words: {other:?}"),
    }
}

#[test]
fn a_typed_text_says_what_is_wrong_with_it_and_nothing_while_it_fits() {
    let say = EnglishCatalog::new();
    assert_eq!(problem("Mia is allergic to peanuts.", false, &say), None);
    // Empty is not a problem to SAY: Add is simply not pressable, and empty instructions clear.
    assert_eq!(problem("  \n ", false, &say), None);
    assert_eq!(problem("", true, &say), None);
    assert_eq!(
        problem(&"a".repeat(MAX_FACT_CHARS + 1), false, &say).as_deref(),
        Some("A fact can be at most 500 characters.")
    );
    // The instructions' own limit and sentence: 501 is fine there.
    assert_eq!(problem(&"a".repeat(MAX_FACT_CHARS + 1), true, &say), None);
    assert_eq!(
        problem(&"a".repeat(MAX_INSTRUCTIONS_CHARS + 1), true, &say).as_deref(),
        Some("Instructions can be at most 2,000 characters.")
    );
    assert_eq!(
        problem("a\u{0007}b", false, &say).as_deref(),
        Some("This text has a character in it that can't be saved.")
    );
    // Counted as the server counts, after its normalisation: the ends' white space is free.
    assert_eq!(
        problem(
            &format!("  {}\r\n", "a".repeat(MAX_FACT_CHARS)),
            false,
            &say
        ),
        None
    );
}

#[test]
fn the_counter_is_the_servers_count_and_is_said_aloud_in_words() {
    let say = EnglishCatalog::new();
    assert_eq!(counter("", MAX_FACT_CHARS), "0 / 500");
    // Scalars, after the trim: an emoji outside the BMP is one, the CRLF is one.
    assert_eq!(counter("  🙂\r\nx ", MAX_FACT_CHARS), "3 / 500");
    assert_eq!(
        counter(&"a".repeat(2001), MAX_INSTRUCTIONS_CHARS),
        "2001 / 2000"
    );
    assert_eq!(
        counter_name("🙂 hi", MAX_FACT_CHARS, &say),
        "Characters: 4 of 500"
    );
    assert!(!refused(&"a".repeat(500), MAX_FACT_CHARS));
    assert!(refused(&"a".repeat(501), MAX_FACT_CHARS));
    assert!(refused("bell\u{0007}", MAX_FACT_CHARS));
    assert!(!refused("", MAX_FACT_CHARS));
}

#[test]
fn the_familys_settings_are_read_the_safer_way() {
    assert_eq!(instructions(None), "");
    assert_eq!(instructions(Some(&FamilyDto::new(3, "The Smiths"))), "");
    let written = FamilyDto {
        ai_instructions: Some("Answer briefly.".to_string()),
        ..FamilyDto::new(3, "The Smiths")
    };
    assert_eq!(instructions(Some(&written)), "Answer briefly.");

    assert_eq!(editors(None), OWNER_ONLY);
    assert_eq!(editors(Some(&FamilyDto::new(3, "The Smiths"))), OWNER_ONLY);
    let editors_of = |value: &str| {
        let family = FamilyDto {
            ai_facts_editors: Some(value.to_string()),
            ..FamilyDto::new(3, "The Smiths")
        };
        editors(Some(&family))
    };
    assert_eq!(editors_of("members"), EVERY_MEMBER);
    assert_eq!(editors_of("owner"), OWNER_ONLY);
    // Anything this client does not know is the owner alone — never more members than meant.
    assert_eq!(editors_of("everyone"), OWNER_ONLY);
    assert_eq!(editors_of("Members"), OWNER_ONLY);
}

#[test]
fn the_byline_names_who_added_it_and_never_a_number() {
    let say = EnglishCatalog::new();
    assert_eq!(added_by(7, 7, Some("Anna"), &say), "Added by you");
    assert_eq!(added_by(11, 7, Some("Bob"), &say), "Added by Bob");
    assert_eq!(added_by(11, 7, Some("  Bob "), &say), "Added by Bob");
    assert_eq!(added_by(11, 7, None, &say), "Added by a former member");
    assert_eq!(added_by(11, 7, Some(" "), &say), "Added by a former member");
}

#[test]
fn each_refusal_is_acted_on_or_said_in_words() {
    let say = EnglishCatalog::new();
    assert_eq!(
        failure(
            &refusal(error_codes::ASSISTANT_CONSENT_REQUIRED, 403),
            Action::Add,
            &say
        ),
        Failure::ConsentRequired
    );
    assert_eq!(
        failure(
            &refusal(error_codes::FACT_NOT_FOUND, 404),
            Action::Remove,
            &say
        ),
        Failure::AlreadyGone
    );
    let cases = [
        (
            error_codes::FACTS_FULL,
            409,
            Action::Add,
            "The family has as many facts as this server keeps. Remove one to make room.",
        ),
        (
            error_codes::FACTS_ALLOWANCE_USED,
            403,
            Action::Add,
            "This family has used its allowance of facts. Remove one to make room.",
        ),
        (
            error_codes::FACTS_UNAVAILABLE,
            403,
            Action::Add,
            "This server can't keep new facts for the assistant right now.",
        ),
        (
            error_codes::NOT_FACT_AUTHOR,
            403,
            Action::Remove,
            "Only whoever added a fact, or the family owner, can remove it.",
        ),
        (
            error_codes::NOT_FAMILY_OWNER,
            403,
            Action::RemoveAll,
            "Only the family owner can remove every fact.",
        ),
        (
            error_codes::NOT_FAMILY_OWNER,
            403,
            Action::Add,
            "Only the family owner can add facts now.",
        ),
        (
            error_codes::VALIDATION,
            400,
            Action::Add,
            "A fact can't be empty, and can be at most 500 characters.",
        ),
        (
            error_codes::NOT_IN_FAMILY,
            403,
            Action::Load,
            "Couldn't load the family's facts.",
        ),
        (
            error_codes::NOT_IN_FAMILY,
            403,
            Action::Add,
            "The server refused it.",
        ),
    ];
    for (code, status, action, words) in cases {
        assert_eq!(
            said(failure(&refusal(code, status), action, &say)),
            words,
            "{code}"
        );
    }
}

/// A request that never arrived is not a refusal (docs/protocol.md, "Error shape"): it is said as
/// one that can be tried again, for every action and the instructions alike.
#[test]
fn a_request_that_never_arrived_is_said_as_such() {
    let say = EnglishCatalog::new();
    for action in [Action::Load, Action::Add, Action::Remove, Action::RemoveAll] {
        assert_eq!(
            said(failure(&ApiError::transport("reset"), action, &say)),
            "Can't reach the server. Try again."
        );
        assert_eq!(
            said(failure(&refusal(error_codes::INTERNAL, 500), action, &say)),
            "Can't reach the server. Try again."
        );
    }
    assert_eq!(
        instructions_failure(&ApiError::transport("reset"), &say),
        "Can't reach the server. Try again."
    );
}

#[test]
fn the_instructions_refused_say_why() {
    let say = EnglishCatalog::new();
    assert_eq!(
        instructions_failure(&refusal(error_codes::VALIDATION, 400), &say),
        "Instructions can be at most 2,000 characters."
    );
    // Anything else as every other assistant setting says it.
    assert_eq!(
        instructions_failure(&refusal(error_codes::NOT_FAMILY_OWNER, 403), &say),
        "Only the family owner can change this."
    );
    assert_eq!(
        instructions_failure(&refusal(error_codes::NOT_IN_FAMILY, 403), &say),
        "Couldn't save that. Try again."
    );
}

#[test]
fn what_is_acted_on_rather_than_said_still_has_words_where_only_words_will_do() {
    let say = EnglishCatalog::new();
    assert_eq!(
        failure_words(&Failure::ConsentRequired, &say),
        "The server refused it."
    );
    assert_eq!(
        failure_words(&Failure::AlreadyGone, &say),
        "The server refused it."
    );
    assert_eq!(
        failure_words(&Failure::Message("As said.".to_string()), &say),
        "As said."
    );
}

/// Every sentence is the reader's catalogue's, not `fc_text`'s English: a table that holds them
/// answers with its own words.
#[test]
fn the_words_are_the_readers_catalogues() {
    let say = JsonCatalog::parse(
        r#"{
            "Added by %@": "Hinzugefügt von %@",
            "Added by you": "Von dir hinzugefügt",
            "Characters: %lld of %lld": "Zeichen: %1$lld von %2$lld",
            "A fact can be at most 500 characters.": "Höchstens 500 Zeichen.",
            "The family has as many facts as this server keeps. Remove one to make room.": "Voll."
        }"#,
        "de",
        Rc::new(PluralTables::empty()),
    )
    .expect("a table");
    assert_eq!(added_by(11, 7, Some("Bob"), &say), "Hinzugefügt von Bob");
    assert_eq!(added_by(7, 7, None, &say), "Von dir hinzugefügt");
    assert_eq!(counter_name("abc", 500, &say), "Zeichen: 3 von 500");
    assert_eq!(
        problem(&"a".repeat(501), false, &say).as_deref(),
        Some("Höchstens 500 Zeichen.")
    );
    assert_eq!(
        said(failure(
            &refusal(error_codes::FACTS_FULL, 409),
            Action::Add,
            &say
        )),
        "Voll."
    );
}
