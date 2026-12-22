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
            let secret: Vec<&str> = c
                .part
                .description()
                .fields
                .iter()
                .filter(|f| f.basic == BasicType::Secret && !person)
                .map(|f| f.name.as_str())
                .collect();
            let mut at = 0;
            for id in listed {
                let Some(oid) = object_id(&id) else { continue };
                let found = store
                    .get(oid)
                    .await
                    .map_err(|_| Refusal::saying(&kinds::INTERNAL, "store"))?;
                let Some(part) = found else { continue };
                view.values
                    .push(Value::new(&format!("{}[{at}].id", c.field), &id));
                for (name, texts) in fields_of(&part.content) {
                    if secret.contains(&name.as_str()) {
                        continue;
                    }
                    view.values.extend(
                        texts
                            .iter()
                            .map(|text| Value::new(&format!("{}[{at}].{name}", c.field), text)),
                    );
                }
                at += 1;
            }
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
