//! The re-stamp of a composed write (`Stamped::with_args`): the sender and the time are kept, only the arguments differ, every proof is dropped.
//! Pattern: Conformance kit - asked through the handlers by key, a spy word sees what the shared word is run with.
#![allow(
    clippy::result_large_err,
    clippy::field_reassign_with_default,
    clippy::type_complexity,
    clippy::arc_with_non_send_sync
)]

mod support;

use std::sync::{Arc, Mutex};

use fs_kernel_interfaces::module::{Actor, Applied, Refusal};
use fs_kernel_interfaces::object::{
    CheckedName as _, Command, CommandKey, Keyed, KindName, Proof, Reply, Stamped,
};
use fs_kernel_types::Utc;
use fs_object_host::{HostUnit, PartLimits, handlers_with_parts, shipped_words};
use fs_objects::By;
use fs_record_words::{RecordWord, ResolvedKind};
use support::parts::*;
use support::{rights, runtime, who};

/// A word that records the sender and the time it was run with, then does what the shared word does.
struct Spy {
    inner: Arc<dyn RecordWord<HostUnit>>,
    seen: Arc<Mutex<Vec<(String, Vec<(String, String)>)>>>,
    /// How many proofs each run still carried.
    proofs: Arc<Mutex<Vec<usize>>>,
}

impl Keyed for Spy {
    fn key(&self) -> &str {
        self.inner.key()
    }
}

impl RecordWord<HostUnit> for Spy {
    fn run<'a>(
        &'a self,
        kind: &'a ResolvedKind,
        unit: &'a HostUnit,
        sent: &'a Stamped,
    ) -> Reply<'a, Applied> {
        let at = format!("{:?}", sent.at());
        let args = sent
            .command()
            .what
            .args
            .iter()
            .map(|a| (a.path.clone(), a.text.clone()))
            .collect();
        self.proofs
            .lock()
            .unwrap()
            .push(sent.command().proofs.len());
        self.seen
            .lock()
            .unwrap()
            .push((format!("{:?}|{at}", sent.who()), args));
        self.inner.run(kind, unit, sent)
    }
}

#[test]
fn the_restamp_keeps_who_and_at_and_changes_only_the_arguments() {
    let spec = &MOVIE;
    let w = world(spec);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let proofs = Arc::new(Mutex::new(Vec::new()));
    let words: Vec<Arc<dyn RecordWord<HostUnit>>> = shipped_words()
        .into_iter()
        .map(|inner| {
            Arc::new(Spy {
                inner,
                seen: Arc::clone(&seen),
                proofs: Arc::clone(&proofs),
            }) as Arc<dyn RecordWord<HostUnit>>
        })
        .collect();
    let (kinds, _) = load(spec.name);
    let handlers =
        handlers_with_parts(&kinds, &words, &rights(&w.owner), &PartLimits::default()).unwrap();
    let unit = HostUnit::new(w.store.clone(), By::new("test", w.owner.clone()));
    let at = Utc::from_millis(1_234_567);
    let stamp = |key: &str, record: Option<&str>, expect: Option<&str>, a: &[(String, String)]| {
        let mut command = Command::new(
            KindName::parse(spec.parent_type).unwrap(),
            "Update",
            &CommandKey::parse(key).unwrap(),
        );
        for (p, t) in a {
            command = command.arg(p, t);
        }
        if let Some(r) = record {
            command = command.on(r);
        }
        command.what.expect =
            expect.and_then(fs_kernel_interfaces::module::RevisionToken::from_wire_text);
        command = command.proving("title", Proof::new("aaa").expect("a proof"));
        command.stamped_by_connection(who(Actor::Person), at)
    };
    let run = |sent: Stamped| -> Result<Applied, Refusal> {
        let handler = handlers.get(&sent.command().what.command).unwrap();
        runtime().block_on(handler.run(&unit, &sent))
    };
    let parts: Vec<Sent> = (0..2).map(|i| fresh((spec.good)(i))).collect();
    let create = stamp(
        "movies.create",
        None,
        None,
        &args(spec.base, spec.field, &parts),
    );
    let sent_who = format!("{:?}|{:?}", create.who(), create.at());
    let made = run(create).expect("a create").record;
    let revision = w.record(spec.parent_key, &made).revision;
    let ids = w.record(spec.parent_key, &made).ids(spec.field);
    let list = [kept(&ids[0], vec![])];
    let update = stamp(
        "movies.update",
        Some(&made),
        Some(&revision),
        &args(&[], spec.field, &list),
    );
    let update_who = format!("{:?}|{:?}", update.who(), update.at());
    run(update).expect("an update");
    let seen = seen.lock().unwrap();
    assert_eq!(
        seen.len(),
        2,
        "both shared words of the composed parent ran"
    );
    assert_eq!(seen[0].0, sent_who, "create: same who, same at");
    assert_eq!(seen[1].0, update_who, "update: same who, same at");
    // only the arguments differ: the part values are gone, the plain ones and the ids are there
    let paths = |i: usize| {
        seen[i]
            .1
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(0), ["title", "credits", "credits"]);
    assert_eq!(seen[1].1, [("credits".to_owned(), ids[0].clone())]);
    // the re-argued command asks for its proofs anew: every proof of the sent command is dropped
    assert_eq!(
        *proofs.lock().unwrap(),
        [0, 0],
        "proofs are dropped after the re-argue"
    );
}
