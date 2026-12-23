//! The in-process door of a sheet module (`HostService::door`): the caller makes the link of a run with `Guarded::connect_run_link`;
//! the host builds no seat, no context, no permit. Row D-1: the door builds, links a live run of a person (the initiator is the person's)
//! and links an ended run (the client then refuses, rpc's rows). The AI stamp of a run is rpc's row and the wrapper's (C9), not the host's.
//! Pattern: Conformance kit - through the real door, in-process; a fake `Permits` stands for the profiles.
#![allow(clippy::result_large_err)]

mod support;

use std::collections::HashMap;

use fs_kernel_interfaces::module::{Actor, Initiator, Refusal};
use fs_kernel_interfaces::object::{
    Budget, CheckedName as _, CommandKey, DEPTH, Frame, Permit, Permits, ProfileRef, Reply,
    SECONDS, STEPS,
};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{AiReaderProfile, Ports, START_COMMAND, Shipped};
use support::samples::service_of;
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

fn ports(person: &fs_kernel_types::PersonRef) -> Ports {
    let budget = Budget::of([(STEPS, 100), (DEPTH, 5), (SECONDS, 3600)]);
    let keys = [format!("{KEY}.create"), START_COMMAND.to_owned()]
        .into_iter()
        .map(|k| CommandKey::parse(&k).expect("a key"));
    let permit = Permit::of(keys, Vec::new(), budget).expect("a permit");
    let store = Profiles(HashMap::from([("work".to_owned(), permit)]));
    let list = AiReaderProfile::from_lines(&format!("{KEY}.create\n")).expect("a list");
    let owner = person.clone();
    Ports::new(
        |_: &Caller| Actor::Person,
        move |_: &Caller| Some(owner.clone()),
    )
    .with_permits(Shipped(store, list))
    .with_ai_switch(|| true)
    .with_stop_ki(|| false)
}

#[test]
fn d1_the_door_links_a_live_run_and_an_ended_one() {
    let root = copy_of_module("tasks", "door");
    let service = service_of("tasks", &root);
    let (_parts, store, me) = service
        .in_memory(std::sync::Arc::new(fs_object_host::NoGroups))
        .expect("a started module");
    let rt = runtime();
    let local = tokio::task::LocalSet::new();
    local.block_on(&rt, async {
        let door = service.door(store, &me, ports(&me)).expect("the door");
        let ports = door.ports().clone();
        let alice = Caller::made_up("alice", None);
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
        assert_eq!(run.initiator(), Initiator::Person, "D-1");
        let _link = door.connect_run_link(&run);
        run.end();
        let _ended = door.connect_run_link(&run);
    });
}
