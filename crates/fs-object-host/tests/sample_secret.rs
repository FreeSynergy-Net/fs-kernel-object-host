//! A sample value for a `secret` field is refused: a secret never travels through the host, and a sample is no exception.
//! Pattern: Conformance kit - one row.
#![allow(clippy::result_large_err)]

mod support;

use fs_object_host::reason;
use support::{copy_of_module, trusting};

use fs_kernel_service_shell::ServiceStart as _;

/// S-9: a secret value is `host.sample.secret`; the same record without it starts.
#[test]
fn s9_a_secret_value_in_a_sample_is_refused() {
    let says = |set: &str| {
        let root = copy_of_module("keys", "s9");
        std::fs::write(root.join("keys/samples.toml"), set).unwrap();
        let service =
            fs_object_host::HostService::with_places("keys", root.clone(), trusting(&root))
                .unwrap();
        service.sample().map(|_| ()).map_err(|e| e.to_string())
    };
    let said = says("[[keys]]\nid = \"a\"\ntitle = \"K\"\ntoken = \"s3cret\"\n").unwrap_err();
    assert!(said.contains(reason::SAMPLE_SECRET), "{said}");
    says("[[keys]]\nid = \"a\"\ntitle = \"K\"\n").expect("without the secret it starts");
}
