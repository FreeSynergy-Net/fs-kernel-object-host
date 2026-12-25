//! A hybrid module through the generic host service (`HostService::with_natives`): the hook only adds what the module brings, every
//! floor stays the host's. Pattern: Conformance kit - one row per way of not starting, and the rows that start.
#![allow(clippy::result_large_err)]

mod support;

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use fs_kernel_interfaces::module::{Applied, ModuleRead as _, Page, PageQuery, Refusal, kinds};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_service_shell::ServiceStart as _;
use fs_object_host::{
    HostService, HostUnit, HostedKind, NativeParts, NativeSource, NativeWord, PageSource, reason,
};
use support::{copy_of_module, trusting};

struct Native(&'static str);

impl Keyed for Native {
    fn key(&self) -> &str {
        self.0
    }
}

impl Handler<HostUnit> for Native {
    fn run<'a>(&'a self, _: &'a HostUnit, _: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async { Err(Refusal::saying(&kinds::UNSUPPORTED, "reached-the-native")) })
    }
}

struct Computed(&'static str);

#[async_trait(?Send)]
impl PageSource for Computed {
    fn form(&self) -> &str {
        self.0
    }

    async fn page(&self, _: &HostUnit, _: &PageQuery) -> Result<Page, Refusal> {
        Ok(Page::default())
    }
}

/// What a test module hands in: the handler keys, the declared words and the computed forms.
struct Source {
    handlers: Vec<&'static str>,
    words: Vec<NativeWord>,
    forms: Vec<&'static str>,
}

impl NativeSource for Source {
    fn parts(&self, _: &[HostedKind]) -> NativeParts {
        NativeParts::none()
            .with_handlers(
                self.handlers
                    .iter()
                    .map(|k| Box::new(Native(k)) as Box<dyn Handler<HostUnit>>)
                    .collect(),
            )
            .with_pages(
                self.forms
                    .iter()
                    .map(|f| Box::new(Computed(f)) as Box<dyn PageSource>)
                    .collect(),
            )
            .with_words(self.words.clone())
    }
}

fn host(test: &str, source: Source) -> HostService {
    let root = copy_of_module("recipe", test);
    service(&root, source)
}

fn service(root: &Path, source: Source) -> HostService {
    HostService::with_places("recipe", root.to_path_buf(), trusting(root))
        .expect("a module name")
        .with_natives(Arc::new(source))
}

fn word(key: &str) -> NativeWord {
    NativeWord::new(key, "Recipe", "Read")
}

fn says(service: &HostService) -> String {
    service.sample().err().expect("no start").to_string()
}

#[test]
fn a_module_with_one_native_word_and_one_computed_form_starts_and_declares_the_word() {
    let service = host(
        "natives-ok",
        Source {
            handlers: vec!["recipe.scale"],
            words: vec![word("recipe.scale")],
            forms: vec!["scaled-recipes"],
        },
    );
    let (parts, _me) = service.sample().expect("the sample starts");
    let declared = parts.declared();
    let facts = declared
        .get("recipe.scale")
        .expect("the native word is declared");
    // the audience of a shared word: an AI is barred unless a kind ceiling opens it; a module cannot open it
    assert!(!matches!(
        facts.ai,
        fs_kernel_interfaces::module::AiAccess::Open
    ));
    assert!(
        declared.get("recipes.create").is_some(),
        "the shared words stay"
    );
}

#[test]
fn a_second_start_declares_the_same_words() {
    let service = host(
        "natives-twice",
        Source {
            handlers: vec!["recipe.scale"],
            words: vec![word("recipe.scale")],
            forms: vec![],
        },
    );
    let keys = |p: &fs_object_host::ObjectHost| -> Vec<String> {
        let mut k: Vec<String> = p.declared().keys().map(str::to_owned).collect();
        k.sort();
        k
    };
    let (first, _) = service.sample().expect("first start");
    let (second, _) = service.sample().expect("second start");
    assert_eq!(keys(&first), keys(&second));
}

#[test]
fn a_native_word_under_a_key_a_kind_of_the_sheet_declares_is_no_start() {
    let service = host(
        "natives-taken",
        Source {
            handlers: vec!["recipe.scale", "recipes.create"],
            words: vec![word("recipe.scale"), word("recipes.create")],
            forms: vec![],
        },
    );
    assert!(says(&service).contains(reason::NATIVE_WORD_TAKEN));
}

#[test]
fn two_native_words_with_one_key_are_no_start() {
    let service = host(
        "natives-dup",
        Source {
            handlers: vec!["recipe.scale"],
            words: vec![word("recipe.scale"), word("recipe.scale")],
            forms: vec![],
        },
    );
    assert!(says(&service).contains(reason::NATIVE_WORD_TWICE));
}

#[test]
fn a_native_handler_the_module_does_not_declare_is_no_start() {
    let service = host(
        "natives-undeclared",
        Source {
            handlers: vec!["recipe.scale"],
            words: vec![],
            forms: vec![],
        },
    );
    assert!(says(&service).contains(reason::NATIVE_UNDECLARED));
}

#[test]
fn a_declared_native_word_no_handler_serves_is_no_start() {
    let service = host(
        "natives-nohandler",
        Source {
            handlers: vec![],
            words: vec![word("recipe.scale")],
            forms: vec![],
        },
    );
    assert!(says(&service).contains(reason::DECLARED_WITHOUT_HANDLER));
}

#[test]
fn a_computed_form_that_a_sheet_form_already_names_is_no_start() {
    // `rows@1.0.0` is a form of the recipe sheet
    let service = host(
        "natives-form",
        Source {
            handlers: vec!["recipe.scale"],
            words: vec![word("recipe.scale")],
            forms: vec!["rows@1.0.0"],
        },
    );
    assert!(says(&service).contains(reason::FORM_TAKEN));
}

#[test]
fn a_word_with_a_key_or_kind_that_is_no_name_is_no_start() {
    let service = host(
        "natives-bad",
        Source {
            handlers: vec!["recipe.scale"],
            words: vec![
                word("recipe.scale"),
                NativeWord::new("Not A Key", "Recipe", "Read"),
            ],
            forms: vec![],
        },
    );
    assert!(says(&service).contains(reason::NATIVE_WORD_BAD));
}

/// The secret floor holds on the path `parts -> into_natives -> start`. A native word that is sent the VALUE of a
/// `secret` field is stopped by the host before the module's handler runs; the same word without it reaches the handler.
#[test]
fn a_native_word_sent_a_secret_value_is_stopped_by_the_host_before_the_module_runs() {
    use fs_kernel_interfaces::module::{Actor, Caller, Context};
    use fs_kernel_interfaces::object::{Command, CommandKey, KindName};
    use fs_kernel_types::{CheckedName as _, Utc};

    let root = copy_of_module("keys", "natives-secret");
    let service = HostService::with_places("keys", root.clone(), trusting(&root))
        .expect("a module name")
        .with_natives(Arc::new(Source {
            handlers: vec!["keys.rotate"],
            words: vec![NativeWord::new("keys.rotate", "Key", "Update")],
            forms: vec![],
        }));
    let (parts, me) = service.sample().expect("the sample starts");
    let cx = Context::from_connection(
        Caller::Connection(fs_kernel_way::Caller::made_up("1000", None)),
        Actor::Person,
        me,
    );
    let handler = fs_rpc::handled::Parts::handlers(&parts)
        .get("keys.rotate")
        .expect("the native word is registered");
    let unit = fs_rpc::handled::Parts::unit(&parts, &cx);
    let detail = |with_secret: bool| {
        let key = CommandKey::parse("keys.rotate").unwrap();
        let mut command = Command::new(KindName::parse("Key").unwrap(), "Update", &key);
        if with_secret {
            command = command.arg("token", "s3cret");
        }
        let sent = command.stamped_by_connection(cx.clone(), Utc::from_millis(0));
        support::runtime()
            .block_on(handler.run(&unit, &sent))
            .err()
            .map(|r| r.detail().to_owned())
            .unwrap_or_default()
    };
    assert_eq!(detail(true), "secret-through-host");
    assert_eq!(detail(false), "reached-the-native");
}
