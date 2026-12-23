//! Owned parts THROUGH the door: the rights of the parent are the rights of its parts, and a person who may not see the parent sees none.
//! Pattern: Conformance kit - one row per promise, asked on the wire side of a `Guarded` over the real host (R-O8, `sees`, changes).

mod support;

use std::sync::Arc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_way::Caller;
use fs_object_host::{ObjectHost, shipped_words};
use fs_rpc::handled::Handled;
use fs_rpc::{Guarded, Ports};
use support::door::{bob, changes, connect, introduce};
use support::parts::*;
use support::{rights, runtime};

fn run<F: std::future::Future>(f: F) -> F::Output {
    tokio::task::LocalSet::new().block_on(&runtime(), f)
}

fn door_of(w: &World) -> Guarded<Handled<ObjectHost>> {
    let (kinds, limits) = load("movie");
    let store: Arc<dyn fs_objects::Store> = w.store.clone();
    let host = ObjectHost::start_composed_open(
        "movie",
        store,
        w.owner.clone(),
        rights(&w.owner),
        declared(&kinds, &[]),
        kinds,
        &shipped_words(),
        fs_object_host::Natives::none(),
        &limits,
    )
    .expect("starts");
    let (owner, other) = (w.owner.clone(), bob());
    let seats = Ports::new(
        |_: &Caller| Actor::Person,
        move |c: &Caller| match c.id() {
            "alice" => Some(owner.clone()),
            "bob" => Some(other.clone()),
            _ => None,
        },
    );
    Guarded::new(Handled::new(host).expect("the core"), seats)
}

async fn invoke(
    c: &form_source::Client,
    command: &str,
    record: &str,
    expect: &str,
    args: &[(String, String)],
) -> bool {
    let mut req = c.invoke_if_request();
    req.get().set_command(command);
    req.get().set_record(record);
    req.get().set_expect(expect);
    let mut list = req.get().init_args(u32::try_from(args.len()).unwrap());
    for (i, (path, text)) in args.iter().enumerate() {
        let i = u32::try_from(i).unwrap();
        list.reborrow().get(i).set_path(path);
        list.reborrow().get(i).set_text(text);
    }
    let answer = req.send().promise.await.expect("answered");
    !answer.get().expect("an answer").get_failed()
}

/// The (record, path, text) of every value of the page `movies`.
async fn shown(c: &form_source::Client) -> Result<Vec<(String, String, String)>, capnp::Error> {
    let mut req = c.page_request();
    req.get().set_form("movies");
    let answer = req.send().promise.await?;
    let page = answer.get()?.get_page()?;
    let mut out = Vec::new();
    for r in page.get_records()? {
        for v in r.get_values()? {
            out.push((
                r.get_id()?.to_string()?,
                v.get_path()?.to_string()?,
                v.get_text()?.to_string()?,
            ));
        }
    }
    Ok(out)
}

#[test]
fn r_o8_the_parts_follow_the_rights_of_the_parent() {
    let spec = &MOVIE;
    let w = world(spec);
    run(async {
        let door = door_of(&w);
        let alice = connect(&door, "alice");
        introduce(&alice, "movies-app").await;
        let parts: Vec<Sent> = (0..2).map(|i| fresh((spec.good)(i))).collect();
        let list = args(spec.base, spec.field, &parts);
        assert!(
            invoke(&alice, "movies.create", "", "", &list).await,
            "the owner writes parts"
        );
        let values = shown(&alice).await.expect("a page");
        assert!(
            values.iter().any(|(_, p, _)| p.starts_with("credits[1].")),
            "the owner sees them with the parent"
        );
        let parent = values
            .iter()
            .find(|(_, p, _)| p == "title")
            .unwrap()
            .0
            .clone();
        let first = values
            .iter()
            .find(|(_, p, _)| p == "credits[0].id")
            .unwrap()
            .2
            .clone();

        let bob = connect(&door, "bob");
        introduce(&bob, "movies-app").await;
        // owner-only: bob may not change the parent, so he may not change its parts
        assert!(
            !invoke(&bob, "movies.create", "", "", &list).await,
            "bob creates nothing"
        );
        let edit = args(
            &[],
            spec.field,
            &[kept(&first, vec![("character".into(), "x".into())])],
        );
        assert!(
            !invoke(&bob, "movies.update", &parent, "1", &edit).await,
            "bob changes no part"
        );
        // `sees` of a part is the parent's: bob sees no parent, so no part
        let theirs = shown(&bob).await.expect("a page");
        assert!(
            theirs.iter().all(|(_, p, _)| !p.starts_with("credits[")),
            "{theirs:?}"
        );
        assert!(theirs.is_empty(), "nothing at all");
        // no change of bob lists a part, and alice's changes name the parent only
        assert_eq!(changes(&bob).await.expect("a page"), Vec::<String>::new());
        let listed = changes(&alice).await.expect("a page");
        assert_eq!(
            listed,
            vec![parent.clone()],
            "the unit's activity is the parent's: no activity per part"
        );
    });
    assert_eq!(w.count(spec.part_type), 2, "bob left nothing behind");
}
