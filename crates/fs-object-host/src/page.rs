//! A page of the records of a kind, by form.
//!
//! Pattern: Repository query - the form names the kind (the sheet says which forms list it); trashed records are left out, so no
//! read word can show them. The wrapper cuts the page by the rights and the hidden fields; nothing here decides who sees what.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{
    Page, PageQuery, RecordView, Refusal, RevisionToken, Value, kinds,
};
use fs_objects::{Query, Store};
use fs_types::BasicType;

use crate::HostedKind;
use crate::map::{fields_of, is_trashed, record_id};

const LIMIT: usize = 50;

pub(crate) async fn page_of(
    store: &dyn Store,
    hosted: &[HostedKind],
    query: &PageQuery,
    person: bool,
) -> Result<Page, Refusal> {
    let kind = hosted
        .iter()
        .find(|h| h.forms.contains(&query.form))
        .ok_or_else(|| Refusal::saying(&kinds::UNKNOWN_FORM, "unknown-form"))?;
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
    let found = store
        .query(&Query::new().of_type(&kind.kind.description().name))
        .await
        .map_err(|_| Refusal::saying(&kinds::INTERNAL, "store"))?;
    let alive: Vec<_> = found.into_iter().filter(|o| !is_trashed(o)).collect();
    let total = alive.len();
    let records = alive
        .iter()
        .skip(offset)
        .take(limit)
        .map(|object| {
            let mut view = RecordView::default();
            view.id = record_id(object.envelope.id);
            view.revision = RevisionToken::from_wire_text(&object.rev.to_string());
            for (name, texts) in fields_of(&object.content) {
                if hidden.contains(&name.as_str()) {
                    continue;
                }
                view.values
                    .extend(texts.iter().map(|text| Value::new(&name, text)));
            }
            view
        })
        .collect();
    let mut page = Page::default();
    page.records = records;
    page.total = Some(total as u64);
    if offset + limit < total {
        page.next = (offset + limit).to_string();
    }
    Ok(page)
}
