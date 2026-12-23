//! The declaration of what the host serves for a hosted kind: the commands of its joined words, with their audience.
//!
//! Pattern: Factory Method (a hosted kind -> the facts of its commands; the audience of a generated word comes from ONE
//! function, [`audience_of`], so a kind ceiling such as `ai_access` plugs in there without a second place).
//! Deviation: the activity of a word is a small table of the five shipped words (closed set, one place).

use fs_kernel_interfaces::module::{CommandFacts, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{CommandKey, KindName};

use fs_kernel_types::CheckedName as _;

use crate::HostedKind;
use crate::sees::AiCeilings;

/// Who may send a generated shared word: the ONE place that decides it. Anyone but an AI seat (`not_for_ai`): a person at
/// their own connection, a bot of the system, a run. A kind ceiling such as `ai_access` plugs in here and nowhere else.
#[must_use]
pub fn audience_of(facts: CommandFacts) -> CommandFacts {
    facts.not_for_ai()
}

/// As [`audience_of`], under the `ai_access` ceiling of the kind: the word stays barred for an AI unless the ceiling opens it
/// (`write` opens create, update, delete and restore, never `purge`; `read` opens no write word). The ceiling only OPENS the audience;
/// rights and the permit of the door still decide (A-1). Bots, module seats and unplaceable senders are refused by the host's own check
/// under every value (the door has no audience "person or AI" yet; see the report).
#[must_use]
pub fn audience_for(
    facts: CommandFacts,
    ceilings: &AiCeilings,
    kind: &str,
    word: &str,
) -> CommandFacts {
    // A shared `purge` is for a PERSON only (no bot, no run, no AI): a floor no ceiling opens. `human_only` is stricter than the AI bar
    // and the contract refuses both together, so the word carries only this one.
    if word == "purge" {
        return facts.for_people_only();
    }
    if ceilings.opens_word(kind, word) {
        facts
    } else {
        audience_of(facts)
    }
}

fn bad(why: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, why)
}

/// The AS2 activity type of a shipped write word.
fn activity_of(word: &str) -> &'static str {
    match word {
        "create" => "Create",
        "delete" | "purge" => "Delete",
        _ => "Update",
    }
}

/// The facts of every command the host serves for `hosted`, one per joined word: key `<kind key>.<word>`, the kind's type
/// name, and the audience of [`audience_of`].
///
/// # Errors
/// `bad-arguments`: a key or a type name the contract does not accept.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn facts_of(hosted: &HostedKind) -> Result<Vec<CommandFacts>, Refusal> {
    facts_under(hosted, &AiCeilings::default())
}

/// As [`facts_of`], the audience of every word under the ceilings `ceilings`.
///
/// # Errors
/// As [`facts_of`].
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn facts_under(
    hosted: &HostedKind,
    ceilings: &AiCeilings,
) -> Result<Vec<CommandFacts>, Refusal> {
    let kind = KindName::parse(&hosted.kind.description().name).map_err(|e| bad(&e.to_string()))?;
    hosted
        .kind
        .words()
        .map(|word| {
            let key = CommandKey::parse(&format!("{}.{word}", hosted.key))
                .map_err(|e| bad(&e.to_string()))?;
            Ok(audience_for(
                CommandFacts::new(key, kind.clone(), activity_of(word)),
                ceilings,
                &hosted.kind.description().name,
                word,
            ))
        })
        .collect()
}

/// The declaration of every hosted kind together.
///
/// # Errors
/// As [`facts_of`], and a declaration the contract refuses as a whole.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn declaration_of(kinds: &[HostedKind]) -> Result<Declaration, Refusal> {
    declaration_under(kinds, &AiCeilings::default())
}

/// As [`declaration_of`], under the `ai_access` ceilings of the sheet.
///
/// # Errors
/// As [`declaration_of`].
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn declaration_under(
    kinds: &[HostedKind],
    ceilings: &AiCeilings,
) -> Result<Declaration, Refusal> {
    let mut facts = Vec::new();
    for hosted in kinds {
        facts.extend(facts_under(hosted, ceilings)?);
    }
    Declaration::of(facts)
}
