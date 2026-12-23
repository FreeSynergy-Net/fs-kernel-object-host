//! The world of the kit: an in-memory host over a sheet, three people and the group they share, and the helpers rows ask.
//!
//! Pattern: Object Mother - `me` owns the store, `alice` is in the fake group, `bob` is nobody's friend; records are put into the store
//! directly (the host-stamped fields of a sheet cannot be set by a word), as the module's natives would write them.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeMap;
use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Caller, Context, ModuleRead as _, Page, PageQuery, Refusal,
};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::{Envelope, ObjectId, Store, StoredObject, Write};
use serde_json::Value;

use crate::by::by_of;
use crate::sees::StaticGroups;
use crate::{HostService, HostedKind, ObjectHost};

/// The world a row runs in.
pub(crate) struct World {
    pub(crate) host: ObjectHost,
    pub(crate) store: Arc<dyn Store>,
    pub(crate) me: PersonRef,
    pub(crate) alice: PersonRef,
    pub(crate) bob: PersonRef,
    /// The group `alice` belongs to (and `bob` does not).
    pub(crate) group: String,
    pub(crate) sheet: Value,
}

fn person() -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new())).expect("a uuid urn"),
        art: PersonArt::Person,
        abzug: None,
    }
}

impl World {
    /// The world over the sheet of `service`.
    ///
    /// # Errors
    /// The text of why the sheet is not readable or not a start.
    pub(crate) fn of(service: &HostService) -> Result<Self, String> {
        let (alice, bob) = (person(), person());
        let group = format!("urn:uuid:{}", ObjectId::new());
        let groups = StaticGroups::default().with(&group, &alice.id.canonical());
        let (host, store, me) = service
            .in_memory(Arc::new(groups))
            .map_err(|e| e.to_string())?;
        let sheet = service.kit_sheet().map_err(|e| e.to_string())?;
        // the witnesses read the JSON form of the SAME typed catalog (one reader of the file; the kit still checks the host against data, not against host code)
        let sheet = sheet.catalog.to_value();
        Ok(Self {
            host,
            store,
            me,
            alice,
            bob,
            group,
            sheet,
        })
    }

    /// The context of `who` in the seat `actor`; the claimed program is empty for everybody (so the changes of the world are one list).
    pub(crate) fn cx(who: &PersonRef, actor: Actor) -> Context {
        // The kit is a shipped part of the crate: it never makes up an operating-system user (no `fake` feature in a release tree). Its people are
        // told apart by their person and seat; the connection is the in-process one.
        let caller = Caller::Connection(fs_kernel_way::Caller::in_process());
        Context::from_connection(caller, actor, who.clone())
    }

    pub(crate) fn person_cx(who: &PersonRef) -> Context {
        Self::cx(who, Actor::Person)
    }

    /// The raw entry of the kind `key` in the sheet.
    pub(crate) fn entry(&self, key: &str) -> Option<&Value> {
        self.sheet
            .get("kinds")?
            .as_array()?
            .iter()
            .find(|e| e.get("kind").and_then(Value::as_str) == Some(key))
    }

    pub(crate) fn kinds(&self) -> &[HostedKind] {
        self.host.hosted()
    }

    /// Puts `object` into the store as the module's natives would.
    pub(crate) fn put(&self, object: StoredObject) {
        let by = by_of(&Self::person_cx(&self.me), &self.me, None);
        let write = Write::Put {
            object,
            expect: None,
        };
        let _ = futures_executor::block_on(self.store.write_by(&by, vec![write]));
    }

    /// A record of type `object` owned by `me` with `fields` (name -> texts).
    pub(crate) fn record(
        &self,
        object: &str,
        fields: &BTreeMap<String, Vec<String>>,
    ) -> StoredObject {
        let content = Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), Value::from(v.clone())))
                .collect(),
        );
        let mut envelope = Envelope::new(object, "kit");
        envelope.attributed_to = Some(self.me.id.canonical());
        StoredObject::new(envelope, object, content)
    }

    /// The page of the first form of `hosted` as `cx` sees it.
    pub(crate) fn page(&self, cx: &Context, form: &str) -> Result<Page, Refusal> {
        let mut query = PageQuery::default();
        query.form = form.into();
        query.limit = 500;
        futures_executor::block_on(self.host.page(cx, query))
    }

    /// The record ids a page of `form` shows to `cx`, and its total.
    pub(crate) fn ids(&self, cx: &Context, form: &str) -> Result<(Vec<String>, u64), Refusal> {
        self.page(cx, form).map(|p| {
            (
                p.records.iter().map(|r| r.id.clone()).collect(),
                p.total.unwrap_or(0),
            )
        })
    }
}
