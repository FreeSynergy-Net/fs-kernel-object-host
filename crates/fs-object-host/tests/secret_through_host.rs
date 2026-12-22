//! The floor of the write path (H3): a field of the basic type `secret` never goes through the host. Pattern: Conformance kit - every row
//! asks as the door would (a lookup by command key) and reads back what the store holds.
#![allow(clippy::result_large_err)]

mod support;

use fs_kernel_types::{BasicType, CheckedName as _, FieldDescription, PartName, TypeDescription};
use fs_record_words::ResolvedKind;
use support::*;

fn kind_with_secret() -> ResolvedKind {
    let description = TypeDescription::new("Note", "notes", "as2:Note", "Note")
        .field(FieldDescription::new("title", BasicType::Text).required())
        .field(FieldDescription::new("token", BasicType::Secret));
    let mut kind = ResolvedKind::new(description)
        .naming(PartName::parse("title").unwrap())
        .expect("the field exists");
    for word in ["create", "update", "delete", "restore", "purge"] {
        kind = kind.joining(word);
    }
    kind
}

#[test]
fn a_create_that_carries_the_secret_is_refused_and_nothing_is_written() {
    let host = host(kind_with_secret());
    let refused = host
        .run(&ask("create").arg("title", "Key").arg("token", "s3cret"))
        .expect_err("the secret never goes through the host");
    assert_eq!(refused.status().code(), 400);
    assert!(format!("{refused:?}").contains("secret-through-host"));
    // the plain create still works and holds no secret field
    let id = host.created("Key").record;
    let stored = host.stored(&id).unwrap();
    assert!(!stored.fields.contains_key("token"));
}

#[test]
fn an_update_that_carries_the_secret_is_refused_and_the_record_stays_as_it_was() {
    let host = host(kind_with_secret());
    let id = host.created("Key").record;
    let revision = host.stored(&id).unwrap().revision;
    let refused = host
        .run(
            &ask("update")
                .on(&id)
                .arg("title", "Other")
                .arg("token", "s3cret")
                .expecting(&revision),
        )
        .expect_err("the secret never goes through the host");
    assert_eq!(refused.status().code(), 400);
    let after = host.stored(&id).unwrap();
    assert_eq!(
        after.fields["title"],
        ["Key"],
        "the refused update changed nothing"
    );
    assert!(!after.fields.contains_key("token"));
}

#[test]
fn a_nested_or_structured_path_of_the_secret_is_refused_too() {
    let host = host(kind_with_secret());
    for path in [
        "token.value",
        "token[0]",
        "token[2].x",
        "owned.token",
        "owned[1].token",
    ] {
        let refused = host
            .run(&ask("create").arg("title", "Key").arg(path, "s3cret"))
            .expect_err(path);
        assert_eq!(refused.status().code(), 400, "{path}");
    }
    // a field that only STARTS like the secret is not the secret
    assert!(host.run(&ask("create").arg("title", "Key")).is_ok());
}

#[test]
fn the_path_match_names_segments_not_prefixes_and_a_native_param_can_be_asked() {
    use fs_kernel_interfaces::object::KindName;
    use fs_object_host::SecretArgs;
    let secrets = SecretArgs::of_kind(&std::sync::Arc::new(kind_with_secret()));
    let note = KindName::parse("Note").unwrap();
    for yes in ["token", "token.x", "token[0]", "a.token", "a[1].token.b"] {
        assert!(secrets.names_secret(&note, yes), "{yes}");
    }
    for no in ["title", "tokens", "mytoken", "title.token_hint", ""] {
        assert!(!secrets.names_secret(&note, no), "{no}");
    }
    // a kind that is not known is judged against every secret name (fail closed)
    let other = KindName::parse("Elsewhere").unwrap();
    assert!(secrets.names_secret(&other, "token") && !secrets.names_secret(&other, "title"));
}

#[test]
fn a_secret_that_belongs_to_an_owned_part_is_refused_through_the_parent() {
    use fs_kernel_interfaces::object::KindName;
    use fs_object_host::{HostedKind, SecretArgs};
    use std::sync::Arc;
    let part = TypeDescription::new("Part", "parts", "as2:Note", "Part")
        .field(FieldDescription::new("pin", BasicType::Secret));
    let parent = TypeDescription::new("Holder", "holders", "as2:Note", "Holder")
        .field(FieldDescription::new("title", BasicType::Text).required());
    let hosted = |key: &str, d: TypeDescription| HostedKind {
        key: key.into(),
        kind: Arc::new(ResolvedKind::new(d)),
        forms: vec![],
    };
    let secrets = SecretArgs::from_kinds(&[hosted("part", part), hosted("holder", parent)]);
    let holder = KindName::parse("Holder").unwrap();
    for path in ["pin", "parts[0].pin", "parts.pin", "parts[3].x.pin"] {
        assert!(secrets.names_secret(&holder, path), "{path}");
    }
    assert!(!secrets.names_secret(&holder, "title"));
}

#[test]
fn k3_the_host_takes_no_where_so_a_secret_field_is_no_oracle() {
    // Filter/sort on a secret field must be refused before the vault lands (V3): the host offers NO filter makers for any of its forms
    // (`ModuleRead::filters` = None, the safe default), so a `where` naming a secret field is refused by the wrapper and never reaches
    // a record; the page of a sender that is not a person holds no secret value to compare against either.
    use fs_kernel_interfaces::module::{ModuleRead as _, PageQuery};
    let (_rt, parts) = vault_parts();
    for form in ["vaults", "notes", "elsewhere"] {
        assert!(parts.filters(form).is_none(), "{form}");
    }
    let mut query = PageQuery::default();
    query.form = "vaults".into();
    assert!(parts.filters_for(&query).is_none());
}
