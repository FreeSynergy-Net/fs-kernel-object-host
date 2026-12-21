//! The REAL start of the host (`HostService::sample` / `open`) gives the store its owner, so the owner can write at once.
//! Pattern: Conformance kit - one row per way the owner is (or is not) there after a start; no test seeds an anchor by hand.
#![allow(clippy::result_large_err)]

mod support;

use std::path::{Path, PathBuf};

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_service_shell::{DataDir, ServiceStart as _};
use fs_object_host::{HostService, ObjectHost};
use fs_rpc::handled::Handled;
use fs_rpc::{Caller, Guarded, Ports};
use fs_trusted_path::SystemPlaces;
use fs_types::PersonRef;
use support::{person_of, runtime};

fn modules() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/modules")
}

fn trusting(root: &Path) -> SystemPlaces {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let uid = std::fs::metadata(root).expect("the test folder").uid();
        SystemPlaces::for_test_uid(vec![root.to_path_buf()], uid)
    }
    #[cfg(windows)]
    {
        SystemPlaces::for_test_as_user(vec![root.to_path_buf()])
    }
}

/// The fixture folder is read in place: it is only read, never written.
fn service() -> HostService {
    let root = modules();
    #[cfg(unix)]
    for dir in [root.clone(), root.join("memo"), root.join("memo/catalog")] {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).expect("the mode");
    }
    HostService::with_places("memo", root.clone(), trusting(&root)).expect("a module name")
}

/// A door over the parts of the REAL start: the system id `alice` is `owner` (a person seat), `bob` is another person, `bot` is the
/// owner's id on a bot seat, anybody else is not known.
fn door(parts: ObjectHost, owner: &PersonRef, other: &PersonRef) -> Guarded<Handled<ObjectHost>> {
    let (owner, other) = (owner.clone(), other.clone());
    let seats = Ports::new(
        |c: &Caller| {
            if c.id() == "bot" {
                Actor::Bot
            } else {
                Actor::Person
            }
        },
        move |c: &Caller| match c.id() {
            "alice" | "bot" => Some(owner.clone()),
            "bob" => Some(other.clone()),
            _ => None,
        },
    );
    Guarded::new(Handled::new(parts).expect("declared == handled"), seats)
}

/// `recipes.create name=<name>` by the connection `who`: whether the door let it through, or the refusal text.
async fn create(door: &Guarded<Handled<ObjectHost>>, who: &str, name: &str) -> Result<(), String> {
    let c: form_source::Client = door.connect(&Caller::new(who, None));
    let mut req = c.introduce_request();
    req.get().set_program("memo-app");
    req.get().set_instance("i-1");
    req.get().set_device("dev-1");
    req.send().promise.await.map_err(|e| e.to_string())?;
    let mut req = c.invoke_if_request();
    req.get().set_command("recipes.create");
    req.get().set_record("");
    req.get().set_expect("");
    let mut args = req.get().init_args(1);
    args.reborrow().get(0).set_path("name");
    args.reborrow().get(0).set_text(name);
    let answer = req.send().promise.await.map_err(|e| e.to_string())?;
    let answer = answer.get().expect("an answer");
    if answer.get_failed() {
        return Err("refused".into());
    }
    Ok(())
}

fn run<F: std::future::Future>(f: F) -> F::Output {
    tokio::task::LocalSet::new().block_on(&runtime(), f)
}

#[test]
fn the_sample_start_lets_its_owner_write() {
    run(async {
        let (parts, me) = service().sample().expect("the sample starts");
        let door = door(parts, &me, &person_of(fs_objects::ObjectId::new()));
        assert_eq!(create(&door, "alice", "Soup").await, Ok(()));
    });
}

#[test]
fn a_start_on_an_empty_data_folder_lets_the_owner_write_and_a_second_start_changes_nothing() {
    let data = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("host-anchor-open");
    let _ = std::fs::remove_dir_all(&data);
    let dir = DataDir::prepare(&data).expect("a private folder");
    let me = person_of(fs_objects::ObjectId::new());
    let nobody = person_of(fs_objects::ObjectId::new());
    let service = service();
    run(async {
        let first = service.open(&dir, &me).await.expect("the first start");
        assert_eq!(
            create(&door(first, &me, &nobody), "alice", "Soup").await,
            Ok(())
        );
        let second = service.open(&dir, &me).await.expect("the second start");
        assert_eq!(
            create(&door(second, &me, &nobody), "alice", "Pie").await,
            Ok(())
        );
        // The store stays the owner's: a start for another person is refused by the store, nothing is born for them.
        assert!(service.open(&dir, &nobody).await.is_err());
    });
}

#[test]
fn a_foreign_person_and_a_bot_seat_cannot_write() {
    run(async {
        let (parts, me) = service().sample().expect("the sample starts");
        let bob = person_of(fs_objects::ObjectId::new());
        let door = door(parts, &me, &bob);
        assert!(
            create(&door, "bob", "Soup").await.is_err(),
            "a foreign person is not the owner"
        );
        assert!(
            create(&door, "bot", "Soup").await.is_err(),
            "a bot seat never writes"
        );
        assert!(
            create(&door, "carol", "Soup").await.is_err(),
            "an unknown connection is refused"
        );
        assert_eq!(
            create(&door, "alice", "Soup").await,
            Ok(()),
            "the owner still can"
        );
    });
}
