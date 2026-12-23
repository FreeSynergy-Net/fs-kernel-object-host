//! The initiator the door stamps, asked of the host's OWN declaration: a generated word is refused to an AI seat, to a module
//! seat and to a bot nobody attested, and answered for a person in person and for a run a person started.
//! Pattern: Conformance kit - through the real door (`Ports::clears_declared`), in-process; a fake `Permits` stands for the profiles.
#![allow(clippy::result_large_err)]

mod support;

use std::collections::HashMap;

use fs_kernel_interfaces::module::{Actor, Refusal};
use fs_kernel_interfaces::object::{
    Budget, CheckedName as _, CommandKey, DEPTH, Frame, Permit, Permits, ProfileRef, Reply,
    SECONDS, STEPS,
};
use fs_kernel_types::{ProviderName, Utc};
use fs_kernel_way::Caller;
use fs_object_host::declaration_of;
use fs_rpc::{AiName, AiReaderProfile, Attested, Ports, START_COMMAND, Seat, Shipped};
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

fn word() -> String {
    format!("{KEY}.create")
}

fn ports(person: &fs_kernel_types::PersonRef) -> Ports {
    let budget = Budget::of([(STEPS, 100), (DEPTH, 5), (SECONDS, 3600)]);
    let keys = [word(), START_COMMAND.to_owned()]
        .into_iter()
        .map(|k| CommandKey::parse(&k).expect("a key"));
    let permit = Permit::of(keys, Vec::new(), budget).expect("a permit");
    let store = Profiles(HashMap::from([("work".to_owned(), permit)]));
    let list = AiReaderProfile::from_lines(&format!("{}\n", word())).expect("a list");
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

async fn detail(ports: &Ports, seat: &Seat) -> Option<String> {
    let declared = declaration_of(&[hosted(note())]).expect("the host's declaration");
    let at = Utc::from_millis(0);
    let asked = ports.clears_declared(seat, &declared, &word(), at).await;
    asked.err().map(|no| no.detail().to_owned())
}

#[tokio::test(flavor = "current_thread")]
async fn a_person_in_person_passes() {
    let ports = ports(&person_of(fs_objects::ObjectId::new()));
    let seat = ports
        .seat(&Caller::made_up("alice", None), None)
        .expect("a seat");
    assert_eq!(detail(&ports, &seat).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn a_run_a_person_started_passes() {
    let ports = ports(&person_of(fs_objects::ObjectId::new()));
    let by = ports
        .seat(&Caller::made_up("alice", None), None)
        .expect("a person");
    let run = ports
        .start_run(
            &by,
            ProfileRef::named("work").unwrap(),
            Frame::new("test", "one"),
            Utc::from_millis(0),
        )
        .await
        .expect("a run");
    let seat = ports
        .seat(&Caller::made_up("botrun", None), Some(run))
        .expect("a run seat");
    assert_eq!(detail(&ports, &seat).await, None);
}

#[tokio::test(flavor = "current_thread")]
async fn an_ai_seat_a_module_seat_and_a_system_bot_are_refused() {
    let ports = ports(&person_of(fs_objects::ObjectId::new()));
    let alice = Caller::made_up("alice", None);
    let from = ports.seat(&alice, None).expect("a seat");
    let name = AiName::parse("claude-strategy").expect("a name");
    let ai = ports
        .narrow_to_ai(&alice, &from, name)
        .await
        .expect("an AI seat");
    let module = Attested::Module(ProviderName::parse("group").expect("a name"));
    let module = ports
        .seat_attested(&alice, None, Some(module))
        .expect("a seat");
    let bot = ports
        .seat(&Caller::made_up("botsys", None), None)
        .expect("a seat");
    for (who, seat) in [("ai", &ai), ("module", &module), ("bot", &bot)] {
        assert_eq!(
            detail(&ports, seat).await.as_deref(),
            Some("ai-not-allowed"),
            "{who}"
        );
    }
}
