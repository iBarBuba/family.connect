//! The family's own assistant in this port's words (docs/protocol.md, "The family's own
//! assistant"; `FamilyFacts.cs`): what is wrong with a typed fact or instructions, the counter under
//! a field, who added a fact, the family's two settings as this client reads them, and each refusal.
//!
//! The RULES are `fc_text::facts`, called and not copied — the server's normalisation and count,
//! the limits, who may add or remove, what a message's menu offers and the prefill. `fc_text`'s own
//! refusals are in the web's words; these are the same sentences through this port's catalogue, so
//! a reader gets them in their own language.

use fc_text::facts::{self, Action, Check, EVERY_MEMBER, Failure, OWNER_ONLY};

use super::house_rules;
use super::string_catalog::StringCatalog;
use crate::protocol::{ApiError, FamilyDto, error_codes};

/// What is wrong with a typed text, in words — `None` while nothing is. `instructions`: the
/// owner's instructions field rather than a fact's — its limit and its sentence. An empty text says
/// nothing: a fact's Add is simply not pressable, and empty instructions are a clear.
pub fn problem(raw: &str, instructions: bool, say: &dyn StringCatalog) -> Option<String> {
    let limit = if instructions {
        facts::MAX_INSTRUCTIONS_CHARS
    } else {
        facts::MAX_FACT_CHARS
    };
    match facts::check(raw, limit) {
        Check::TooLong(_) if instructions => Some(
            say.get("Instructions can be at most 2,000 characters.")
                .to_string(),
        ),
        Check::TooLong(_) => Some(say.get("A fact can be at most 500 characters.").to_string()),
        Check::ControlCharacter => Some(
            say.get("This text has a character in it that can't be saved.")
                .to_string(),
        ),
        Check::Empty | Check::Fits(_) => None,
    }
}

/// Whether the counter is drawn as a refusal: past the limit, or holding a character the server
/// refuses.
pub fn refused(raw: &str, limit: usize) -> bool {
    matches!(
        facts::check(raw, limit),
        Check::TooLong(_) | Check::ControlCharacter
    )
}

/// The counter under a field, "n / limit" — n as the server counts it, after its normalisation.
pub fn counter(raw: &str, limit: usize) -> String {
    format!("{} / {limit}", facts::length(&facts::normalize(raw)))
}

/// The counter as a screen reader says it: "Characters: n of limit".
pub fn counter_name(raw: &str, limit: usize, say: &dyn StringCatalog) -> String {
    let count = facts::length(&facts::normalize(raw));
    say.format("Characters: %lld of %lld", &[&count, &limit])
}

/// The family's instructions as stored: none, on a server that predates them, is `""`.
pub fn instructions(family: Option<&FamilyDto>) -> &str {
    family
        .and_then(|family| family.ai_instructions.as_deref())
        .unwrap_or("")
}

/// Who may add, as this client draws it: [`EVERY_MEMBER`] only when the server says exactly that —
/// anything else, and absent, is the owner alone, the safer reading.
pub fn editors(family: Option<&FamilyDto>) -> &'static str {
    match family.and_then(|family| family.ai_facts_editors.as_deref()) {
        Some(EVERY_MEMBER) => EVERY_MEMBER,
        _ => OWNER_ONLY,
    }
}

/// Who added a fact, in a byline: "you", their name, or — once they are gone from the family — "a
/// former member", never a number. `name` is the member's name while they are still in the
/// family, else `None`.
pub fn added_by(added_by: i64, me: i64, name: Option<&str>, say: &dyn StringCatalog) -> String {
    if added_by == me {
        return say.get("Added by you").to_string();
    }
    match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => say.format("Added by %@", &[&name]),
        None => say.get("Added by a former member").to_string(),
    }
}

/// A refusal, for `action`, as the facts screens act on it — in this client's words. A request
/// that never arrived says so; an unknown code reads as a refusal, or as a list that did not load.
pub fn failure(error: &ApiError, action: Action, say: &dyn StringCatalog) -> Failure {
    if error.transient() {
        return Failure::Message(say.get("Can't reach the server. Try again.").to_string());
    }
    let words = match error.code.as_str() {
        error_codes::ASSISTANT_CONSENT_REQUIRED => return Failure::ConsentRequired,
        error_codes::FACT_NOT_FOUND => return Failure::AlreadyGone,
        error_codes::FACTS_FULL => {
            say.get("The family has as many facts as this server keeps. Remove one to make room.")
        }
        error_codes::FACTS_ALLOWANCE_USED => {
            say.get("This family has used its allowance of facts. Remove one to make room.")
        }
        error_codes::FACTS_UNAVAILABLE => {
            say.get("This server can't keep new facts for the assistant right now.")
        }
        error_codes::NOT_FACT_AUTHOR => {
            say.get("Only whoever added a fact, or the family owner, can remove it.")
        }
        error_codes::NOT_FAMILY_OWNER if action == Action::RemoveAll => {
            say.get("Only the family owner can remove every fact.")
        }
        error_codes::NOT_FAMILY_OWNER => say.get("Only the family owner can add facts now."),
        error_codes::VALIDATION => {
            say.get("A fact can't be empty, and can be at most 500 characters.")
        }
        _ if action == Action::Load => say.get("Couldn't load the family's facts."),
        _ => say.get("The server refused it."),
    };
    Failure::Message(words.to_string())
}

/// A refusal's words, whatever it was: [`Failure::Message`]'s own, and "The server refused it." for
/// the two that are acted on rather than said — for a place that can only say something.
pub fn failure_words(failure: &Failure, say: &dyn StringCatalog) -> String {
    match failure {
        Failure::Message(words) => words.clone(),
        Failure::ConsentRequired | Failure::AlreadyGone => {
            say.get("The server refused it.").to_string()
        }
    }
}

/// The owner's instructions refused, in words: never arrived, too long by the server's count, or
/// anything else as the other assistant settings say it.
pub fn instructions_failure(error: &ApiError, say: &dyn StringCatalog) -> String {
    if error.transient() {
        say.get("Can't reach the server. Try again.").to_string()
    } else if error.code == error_codes::VALIDATION {
        say.get("Instructions can be at most 2,000 characters.")
            .to_string()
    } else {
        house_rules::assistant_failure(&error.code, say)
    }
}
