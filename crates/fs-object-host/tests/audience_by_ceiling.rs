//! S2 (Advisor2 X1): the audience of every generated word, per `ai_access` value, through the real door. `no`: every word is barred for an
//! AI; `read`: every WRITE word is barred; `write`: create, update, delete, restore open, purge always barred. In every value a person in
//! person and a run a person started pass; an AI seat, a module seat and a system bot are refused.
//! Pattern: Conformance kit - through the real door (`Ports::clears_declared`), in-process; a fake `Permits` stands for the profiles.
#![allow(clippy::result_large_err)]

mod support;

use std::collections::HashMap;

use fs_kernel_interfaces::module::{Actor, Refusal};
use fs_kernel_interfaces::object::{
    Budget, CheckedName as _, CommandKey, DEPTH, Frame, Permit, Permits, ProfileRef, Reply,
    SECONDS, STEPS,
};
use std::collections::BTreeMap;

use fs_kernel_types::{ProviderName, Utc};
use fs_object_host::{AiAccess, AiCeilings, declaration_under};
use fs_rpc::{AiName, AiReaderProfile, Attested, Caller, Ports, START_COMMAND, Seat, Shipped};
use support::*;

struct Profiles(HashMap<String, Permit>);

impl Permits for Profiles {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        let found = self.0.get(profile.name()).cloned();
        Box::pin(std::future::ready(
            found.ok_or_else(|| Refusal::forbidden("unknown-profile")),
        ))
    }
}

const WORDS: [&str; 5] = ["create", "update", "delete", "restore", "purge"];

fn key(word: &str) -> String {
    format!("{KEY}.{word}")
}

fn ports(person: &fs_kernel_types::PersonRef) -> Ports {
    let budget = Budget::of([(STEPS, 100), (DEPTH, 5), (SECONDS, 3600)]);
    let keys = WORDS
        .iter()
        .map(|w| key(w))
        .chain([START_COMMAND.to_owned()])
        .map(|k| CommandKey::parse(&k).expect("a key"));
    let permit = Permit::of(keys, Vec::new(), budget).expect("a permit");
    let store = Profiles(HashMap::from([("work".to_owned(), permit)]));
    let lines = WORDS.iter().map(|w| key(w)).collect::<Vec<_>>().join("\n") + "\n";
    let list = AiReaderProfile::from_lines(&lines).expect("a list");
    let owner = person.clone();
    Ports::new(
        |c: &Caller| {
            if c.id().starts_with("bot") {
                Actor::Bot
            } else {
                Actor::Person
            }
        },
        move |_: &Caller| Some(owner.clone()),
    )
    .with_permits(Shipped(store, list))
    .with_ai_switch(|| true)
    .with_stop_ki(|| false)
}

async fn detail(ports: &Ports, seat: &Seat, under: AiAccess, word: &str) -> Option<String> {
    let ceilings = AiCeilings::of(BTreeMap::from([("Note".to_owned(), under)]));
    let declared = declaration_under(&[hosted(note())], &ceilings).expect("the host's declaration");
    let at = Utc::from_millis(0);
    let asked = ports.clears_declared(seat, &declared, &key(word), at).await;
    asked.err().map(|no| no.detail().to_owned())
}

/// Whether an AI seat may send `word` under `under`: the table of the ceiling (never purge).
fn ai_may(under: AiAccess, word: &str) -> bool {
    matches!(under, AiAccess::Write) && word != "purge"
}

#[tokio::test(flavor = "current_thread")]
async fn the_audience_follows_the_ceiling_for_every_sender() {
    for under in [AiAccess::No, AiAccess::Read, AiAccess::Write] {
        let ports = ports(&person_of(fs_objects::ObjectId::new()));
        let alice = Caller::new("alice", None);
        let person = ports.seat(&alice, None).expect("a seat");
        let run = ports
            .start_run(
                &person,
                ProfileRef::named("work").unwrap(),
                Frame::new("test", "one"),
                Utc::from_millis(0),
            )
            .await
            .expect("a run");
        let run_seat = ports
            .seat(&Caller::new("botrun", None), Some(run))
            .expect("a run seat");
        let ai = ports
            .narrow_to_ai(
                &alice,
                &person,
                AiName::parse("claude-strategy").expect("a name"),
            )
            .await
            .expect("an AI seat");
        let module = Attested::Module(ProviderName::parse("group").expect("a name"));
        let module = ports
            .seat_attested(&alice, None, Some(module))
            .expect("a seat");
        let bot = ports
            .seat(&Caller::new("botsys", None), None)
            .expect("a seat");
        for word in WORDS {
            for (who, seat) in [("person", &person), ("person-started run", &run_seat)] {
                assert_eq!(
                    detail(&ports, seat, under, word).await,
                    None,
                    "{under:?} {word} {who}"
                );
            }
            // The audience only OPENS the word to an AI (A-1: it grants nothing): the AI's own profile may still say `ai-read-only`.
            let got = detail(&ports, &ai, under, word).await;
            let barred = got.as_deref() == Some("ai-not-allowed");
            assert_eq!(barred, !ai_may(under, word), "{under:?} {word} ai: {got:?}");
            // A module seat and a system bot are refused under every value (by the audience or by their profile).
            for (who, seat) in [("module", &module), ("bot", &bot)] {
                assert!(
                    detail(&ports, seat, under, word).await.is_some(),
                    "{under:?} {word} {who}"
                );
            }
        }
    }
}
