//! The declaration of what the host serves for a hosted kind: the commands of its joined words, with their audience.
//!
//! Pattern: Factory Method (a hosted kind -> the facts of its commands; the audience of a generated word comes from ONE
//! function, [`audience_of`], so a kind ceiling such as `ai_access` plugs in there without a second place).
//! Deviation: the activity of a word is a small table of the five shipped words (closed set, one place).

use fs_kernel_interfaces::module::{CommandFacts, Declaration, Refusal, kinds};
use fs_kernel_interfaces::object::{CommandKey, KindName};

use fs_types::CheckedName as _;

use crate::HostedKind;

/// Who may send a generated shared word: the ONE place that decides it. Fail closed: only a person at their own connection
/// (`for_people_only`), until the step that separates AI senders from runs exists (`Audience::not_ai()`, card in the host
/// CHECKLIST). This is the ONE line that changes then.
#[must_use]
pub fn audience_of(facts: CommandFacts) -> CommandFacts {
    facts.for_people_only()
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
    let kind = KindName::parse(&hosted.kind.description().name).map_err(|e| bad(&e.to_string()))?;
    hosted
        .kind
        .words()
        .map(|word| {
            let key = CommandKey::parse(&format!("{}.{word}", hosted.key))
                .map_err(|e| bad(&e.to_string()))?;
            Ok(audience_of(CommandFacts::new(
                key,
                kind.clone(),
                activity_of(word),
            )))
        })
        .collect()
}

/// The declaration of every hosted kind together.
///
/// # Errors
/// As [`facts_of`], and a declaration the contract refuses as a whole.
#[allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract
pub fn declaration_of(kinds: &[HostedKind]) -> Result<Declaration, Refusal> {
    let mut facts = Vec::new();
    for hosted in kinds {
        facts.extend(facts_of(hosted)?);
    }
    Declaration::of(facts)
}
