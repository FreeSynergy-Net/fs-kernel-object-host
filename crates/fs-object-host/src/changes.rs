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
use crate::map::record_id;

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

/// The command key behind the change `change` of the asking program: `None` for a change of another program (as if there were none),
/// an unknown change, an older row and a change written without a command.
///
/// # Errors
/// The store's own refusal.
pub(crate) async fn command_of(
    store: &dyn Store,
    cx: &Context,
    change: &str,
) -> Result<Option<String>, Refusal> {
    let Ok(id) = change.parse::<fs_objects::ActivityId>() else {
        return Ok(None);
    };
    let mut filter = ChangeFilter::default();
    filter.program = Some(cx.claimed().program.clone());
    let heads = store.changes_by(&filter).await.map_err(|e| of_error(&e))?;
    Ok(heads
        .into_iter()
        .find(|head| head.id == id)
        .and_then(|head| head.command))
}
