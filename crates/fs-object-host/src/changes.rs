//! The changes of the asking program, newest first (a named run is refused until the door stamps the run of a connection).
//!
//! Pattern: Adapter (`Store::changes_by` -> `ChangePage`) - the store lists the head of every unit of change ascending by id; this turns
//! one page of it into the contract's pages, newest first. A change whose command is not known still reads (its kind says what it
//! was). Deviation: the store pages ascending, so the pages here are cut from the whole list of the program or the run (the cursor is
//! the decimal number of changes already given); pushing the newest-first order into the store is a card.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{ChangePage, ChangesQuery, Context, Refusal, kinds};
use fs_kernel_service_kit::change::{Seen, change_ref};
use fs_objects::{ChangeFilter, Store};

use crate::failure::of_error;
use crate::map::{PART_OF, object_id, record_id};
use crate::sees::{Reading, Session};

/// The page size when the asker names none.
const DEFAULT_LIMIT: usize = 50;
/// The largest page.
const MAX_LIMIT: usize = 200;

fn bad(why: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, why)
}

/// One page of the changes of the asking program (or of `query.run`), newest first.
///
/// # Errors
/// `bad-arguments` for a cursor that is no number; `unsupported` for a scope or a form (the host keeps no scopes and has no form
/// per change yet); the store's own refusal.
pub(crate) async fn changes_of(
    store: &dyn Store,
    cx: &Context,
    query: &ChangesQuery,
    reading: &Reading,
) -> Result<ChangePage, Refusal> {
    if !query.scope.is_empty() || !query.form.is_empty() {
        return Err(Refusal::saying(
            &kinds::UNSUPPORTED,
            "changes by scope or form",
        ));
    }
    // A named run is taken from nobody's say-so: any connection could name any run. Until the door stamps the run a connection belongs
    // to, every named run is refused (the changes of the asking program are the only changes read here).
    if !query.run.is_empty() {
        return Err(Refusal::saying(
            &kinds::UNSUPPORTED,
            "changes of a named run",
        ));
    }
    let offset: usize = if query.cursor.is_empty() {
        0
    } else {
        query.cursor.parse().map_err(|_| bad("bad-cursor"))?
    };
    let limit = match usize::try_from(query.limit).unwrap_or(MAX_LIMIT) {
        0 => DEFAULT_LIMIT,
        n => n.min(MAX_LIMIT),
    };
    let mut filter = ChangeFilter::default();
    filter.program = Some(cx.claimed().program.clone());
    let mut heads = store.changes_by(&filter).await.map_err(|e| of_error(&e))?;
    heads.reverse();
    // S5: a change is listed only while the reader sees its record NOW: a record that became unseen stops appearing, a purged one leaves
    // no tombstone, and a record that became seen shows up with its CURRENT state (the page), not the history before.
    if reading.guard().is_some() {
        let session = Session::default();
        let mut kept = Vec::new();
        for head in heads.into_iter().take(reading.scan()) {
            if seen_now(store, reading, &session, head.object).await {
                kept.push(head);
            }
        }
        heads = kept;
    }
    let total = heads.len();
    let changes = heads
        .iter()
        .skip(offset)
        .take(limit)
        .map(|head| {
            let seen = Seen {
                object: record_id(head.object),
                undoes: head.target.map(|t| t.as_uuid().as_u128()),
            };
            change_ref(head, &seen)
        })
        .collect::<Vec<_>>();
    let given = offset.saturating_add(changes.len());
    let next = if given < total {
        given.to_string()
    } else {
        String::new()
    };
    let mut page = ChangePage::default();
    page.changes = changes;
    page.next = next;
    Ok(page)
}

/// Whether the reader sees, as a kind it may read, the record `id` (or the parent of a part) now; a record that is gone is not seen.
async fn seen_now(
    store: &dyn Store,
    reading: &Reading,
    session: &Session,
    id: fs_objects::ObjectId,
) -> bool {
    let Ok(Some(mut object)) = store.get(id).await else {
        return false;
    };
    if let Some(parent) = object.index.get(PART_OF).and_then(|p| p.first()).cloned() {
        let Some(parent) = object_id(&parent) else {
            return false;
        };
        let Ok(Some(owner)) = store.get(parent).await else {
            return false;
        };
        object = owner;
    }
    reading.admits_kind(&object.content_type) && reading.visible(session, &object).await
}
