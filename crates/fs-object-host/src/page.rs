//! A page of the records of a kind, by form.
//!
//! Pattern: Repository query - the form names the kind (the sheet says which forms list it); trashed records are left out, so no
//! read word can show them. The wrapper cuts the page by the rights and the hidden fields; nothing here decides who sees what.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{
    Page, PageQuery, RecordView, Refusal, RevisionToken, Value, kinds,
};
use fs_kernel_types::BasicType;
use fs_objects::{Query, Store};

use crate::limits::{PART_DEPTH_HARD_MAX, PARTS_HARD_MAX};
use crate::map::{fields_of, is_trashed, object_id, record_id};
use crate::sees::{Reading, Session};
use crate::text::{TextField, TextFields, TextKind, TextMap, codec};
use crate::{HostedKind, PartKinds};

/// The answer for a text field: the representative in `text` (what an old reader shows) and, for a `line`, the FULL map in `text_map`;
/// whatever the caller's language (the host never picks one, the text object does when it is shown). A `prose` map has no slot in the
/// answer yet (card: `Value` carries a `Line` only), so it answers its representative.
fn whole_text(
    object: &fs_objects::StoredObject,
    field: &TextField,
    held: Option<&String>,
) -> Value {
    let map: TextMap = codec::read(&object.index, held.map(String::as_str), &field.field);
    let mut value = Value::new(
        &field.field,
        codec::representative(&map).unwrap_or_default(),
    );
    if field.kind == TextKind::Line
        && let Some(line) = map
            .line()
            .filter(|l| l.languages().count() > 1 || map.get(None).is_none())
    {
        value.text_map = line;
    }
    value
}

const LIMIT: usize = 50;

pub(crate) async fn page_of(
    store: &dyn Store,
    hosted: &[HostedKind],
    parts: &PartKinds,
    texts: &TextFields,
    query: &PageQuery,
    person: bool,
    reading: &Reading,
) -> Result<Page, Refusal> {
    let kind = hosted
        .iter()
        .find(|h| h.forms.contains(&query.form))
        .ok_or_else(|| Refusal::saying(&kinds::UNKNOWN_FORM, "unknown-form"))?;
    // A part is read through its parent, never alone: its form is answered as a form nobody has (no hint that parts exist).
    if parts.is_part_type(&kind.kind.description().name) {
        return Err(Refusal::saying(&kinds::UNKNOWN_FORM, "unknown-form"));
    }
    // An AI under `no` (and a sender nobody can place) is told what is told of a form nobody has: no hint that the kind is there.
    if !reading.admits_kind(&kind.kind.description().name) {
        return Err(Refusal::saying(&kinds::UNKNOWN_FORM, "unknown-form"));
    }
    let offset: usize = if query.cursor.is_empty() {
        0
    } else {
        query
            .cursor
            .parse()
            .map_err(|_| Refusal::saying(&kinds::BAD_ARGUMENTS, "cursor"))?
    };
    let limit = if query.limit == 0 {
        LIMIT
    } else {
        query.limit as usize
    };
    // Floor, no profile may weaken it: a field of the basic type `secret` is shown only to a person at their own connection
    // (never to a bot, a run, an AI or a module), whatever the rights say.
    let hidden: Vec<&str> = kind
        .kind
        .description()
        .fields
        .iter()
        .filter(|f| f.basic == BasicType::Secret && !person)
        .map(|f| f.name.as_str())
        .collect();
    let alive = visible_records(store, kind, reading).await?;
    let total = alive.len();
    let mut records = Vec::new();
    for object in alive.iter().skip(offset).take(limit) {
        let mut view = RecordView::default();
        view.id = record_id(object.envelope.id);
        view.revision = RevisionToken::from_wire_text(&object.rev.to_string());
        let composed = parts.of_parent(&object.content_type);
        let text_fields = texts;
        for (name, texts) in fields_of(&object.content) {
            // The ids of the parts are not a value of the parent: the parts come nested, in order, as `field[N].part-field`.
            if hidden.contains(&name.as_str()) || composed.iter().any(|c| c.field == name) {
                continue;
            }
            if let Some(field) = text_fields.find(&object.content_type, &name) {
                view.values.push(whole_text(object, field, texts.first()));
                continue;
            }
            view.values
                .extend(texts.iter().map(|text| Value::new(&name, text)));
        }
        for c in composed {
            let listed = fields_of(&object.content)
                .remove(&c.field)
                .unwrap_or_default();
            // the whole tree of this field: bounded by the code ceilings, never by a sheet value that was lowered after the data was written
            let mut budget = PARTS_HARD_MAX;
            read_parts(
                store,
                parts,
                c,
                listed,
                &c.field,
                person,
                1,
                &mut budget,
                &mut view.values,
            )
            .await?;
        }
        records.push(view);
    }
    let mut page = Page::default();
    page.records = records;
    page.total = Some(total as u64);
    if offset + limit < total {
        page.next = (offset + limit).to_string();
    }
    Ok(page)
}

/// The parts `listed` of the composed field `c` as `prefix[N].id` and `prefix[N].name`, and below each part the parts it holds
/// (`prefix[N].child[M]...`). A secret field of a part kind is left out unless the reader is a person. Depth and count stop at the CODE
/// ceilings ([`PART_DEPTH_HARD_MAX`], [`PARTS_HARD_MAX`] for the whole tree): a record written under a bound that was lowered later stays
/// readable up to the ceiling.
#[allow(clippy::too_many_arguments)] // one recursion, the bounds ride with it
fn read_parts<'a>(
    store: &'a dyn Store,
    parts: &'a PartKinds,
    c: &'a crate::parts::Composed,
    listed: Vec<String>,
    prefix: &'a str,
    person: bool,
    depth: usize,
    budget: &'a mut usize,
    out: &'a mut Vec<Value>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), Refusal>> + 'a>> {
    Box::pin(async move {
        if depth > PART_DEPTH_HARD_MAX {
            return Ok(());
        }
        let secret: Vec<&str> = c
            .part
            .description()
            .fields
            .iter()
            .filter(|f| f.basic == BasicType::Secret && !person)
            .map(|f| f.name.as_str())
            .collect();
        let held = parts.of_parent(&c.part.description().name);
        let mut at = 0;
        for id in listed {
            if *budget == 0 {
                return Ok(());
            }
            let Some(oid) = object_id(&id) else { continue };
            let found = store
                .get(oid)
                .await
                .map_err(|_| Refusal::saying(&kinds::INTERNAL, "store"))?;
            let Some(part) = found else { continue };
            *budget -= 1;
            out.push(Value::new(&format!("{prefix}[{at}].id"), &id));
            let mut fields = fields_of(&part.content);
            for (name, texts) in &fields {
                if secret.contains(&name.as_str()) || held.iter().any(|h| &h.field == name) {
                    continue;
                }
                out.extend(
                    texts
                        .iter()
                        .map(|text| Value::new(&format!("{prefix}[{at}].{name}"), text)),
                );
            }
            for child in held {
                let below = fields.remove(&child.field).unwrap_or_default();
                if below.is_empty() {
                    continue;
                }
                let nested = format!("{prefix}[{at}].{}", child.field);
                read_parts(
                    store,
                    parts,
                    child,
                    below,
                    &nested,
                    person,
                    depth + 1,
                    budget,
                    out,
                )
                .await?;
            }
            at += 1;
        }
        Ok(())
    })
}

/// The live records of the kind this reader sees: `sees` BEFORE anything is counted, cut or matched, so the page, the total and the cursor
/// are over what this reader sees, from the first `scan` records at most (S7). The wrapper's filter then runs over what is left, so a term
/// an unseen record holds changes nothing here (W-2).
async fn visible_records(
    store: &dyn Store,
    kind: &HostedKind,
    reading: &Reading,
) -> Result<Vec<fs_objects::StoredObject>, Refusal> {
    let found = store
        .query(&Query::new().of_type(&kind.kind.description().name))
        .await
        .map_err(|_| Refusal::saying(&kinds::INTERNAL, "store"))?;
    let session = Session::default();
    let mut alive = Vec::new();
    for object in found
        .into_iter()
        .filter(|o| !is_trashed(o))
        .take(reading.scan())
    {
        if reading.visible(&session, &object).await {
            alive.push(object);
        }
    }
    Ok(alive)
}
