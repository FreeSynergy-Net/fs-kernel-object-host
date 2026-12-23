//! The host THROUGH the door: `ObjectHost` -> `Handled` -> `Guarded` -> a `FormSource` client per connection, in process.
//! Pattern: Object Mother (the door of the test store, a connection per person) + Test double helpers (the asks as the wire says them).

use std::sync::Arc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_types::PersonRef;
use fs_kernel_way::Caller;
use fs_object_host::{ObjectHost, declaration_of, shipped_words};
use fs_rpc::handled::Handled;
use fs_rpc::{FixedPerson, Guarded, Ports};

use super::*;

/// The second person: not the owner of the store.
pub fn bob() -> PersonRef {
    person_of(fs_objects::ObjectId::new())
}

/// The door of `host`: the system id `alice` is the owner, `bob` is somebody else, anybody else is not known.
pub fn door(host: &Host, other: &PersonRef) -> Guarded<Handled<ObjectHost>> {
    let store: Arc<dyn fs_objects::Store> = host.store.clone();
    let kind = hosted(note());
    let host_parts = ObjectHost::start_open(
        KEY,
        store,
        host.owner.clone(),
        rights(&host.owner),
        declaration_of(std::slice::from_ref(&kind)).expect("a declaration"),
        vec![kind],
        &shipped_words(),
    )
    .expect("the host starts");
    let (owner, other) = (host.owner.clone(), other.clone());
    let seats = Ports::new(
        |_: &Caller| Actor::Person,
        move |c: &Caller| match c.id() {
            "alice" => Some(owner.clone()),
            "bob" => Some(other.clone()),
            _ => None,
        },
    );
    Guarded::new(Handled::new(host_parts).expect("the core"), seats)
}

pub fn connect(door: &Guarded<Handled<ObjectHost>>, who: &str) -> form_source::Client {
    door.connect(&Caller::made_up(who, None))
}

pub async fn introduce(c: &form_source::Client, program: &str) {
    let mut req = c.introduce_request();
    req.get().set_program(program);
    req.get().set_instance("i-1");
    req.get().set_device("dev-1");
    req.send().promise.await.expect("introduced");
}

/// `note.create` with a title; whether the door let it through.
pub async fn create(c: &form_source::Client, title: &str) -> bool {
    let mut req = c.invoke_if_request();
    req.get().set_command("note.create");
    req.get().set_record("");
    req.get().set_expect("");
    let mut args = req.get().init_args(1);
    args.reborrow().get(0).set_path("title");
    args.reborrow().get(0).set_text(title);
    let answer = req.send().promise.await.expect("answered");
    !answer.get().expect("an answer").get_failed()
}

/// The ids of the records of `notes@1.0.0` in `scope` ("" = all).
pub async fn records(c: &form_source::Client, scope: &str) -> Result<Vec<String>, capnp::Error> {
    let mut req = c.page_request();
    req.get().set_form("notes");
    req.get().set_scope(scope);
    let answer = req.send().promise.await?;
    let page = answer.get()?.get_page()?;
    page.get_records()?
        .iter()
        .map(|r| Ok(r.get_id()?.to_string()?))
        .collect()
}

/// The objects of the changes the door lists (newest first), or the refusal.
pub async fn changes(c: &form_source::Client) -> Result<Vec<String>, capnp::Error> {
    let req = c.changes_request();
    let answer = req.send().promise.await?;
    answer
        .get()?
        .get_items()?
        .iter()
        .map(|i| Ok(i.get_object()?.to_string()?))
        .collect()
}

/// `changes` with a scope and a named run: whether the door refused it.
pub async fn changes_refused(c: &form_source::Client, scope: &str, run: &str) -> bool {
    let mut req = c.changes_request();
    req.get().set_scope(scope);
    req.get().set_run(run);
    req.send().promise.await.is_err()
}
