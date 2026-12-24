//! Which parts a unit may touch: only those their parent listed in this unit, and only what really is a part of that parent.
//!
//! Pattern: Guard - a part is valid only together with its parent. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::collections::BTreeSet;

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_objects::{ObjectId, StoredObject};

use super::HostUnit;
use crate::failure::of_error;
use crate::map::{PART_OF, fields_of, object_id, record_id};
use crate::part_plan::StoredTree;
use crate::parts::{Composed, PartKinds};

impl HostUnit {
    pub(super) fn is_opened(&self, id: ObjectId) -> bool {
        self.opened
            .lock()
            .is_ok_and(|opened| opened.contains(&record_id(id)))
    }

    /// The parts `object` lists (when it is a record of this scope's kind) may be read and written from now on.
    pub(super) fn open_parts_of(&self, object: &StoredObject) {
        let Some(scope) = &self.scope else { return };
        if object.content_type != scope.own {
            return;
        }
        let fields = fields_of(&object.content);
        let listed = self
            .parts
            .of_parent(&scope.own)
            .iter()
            .flat_map(|c| fields.get(&c.field).into_iter().flatten().cloned());
        if let Ok(mut opened) = self.opened.lock() {
            opened.extend(listed);
        }
    }

    /// The parts stored under the ids `ids`, in that order (one that is gone is left out).
    ///
    /// Every object found must BE a part: of the part kind `part_type` and owned by `owner` (its `part_of`). Anything else in the list
    /// is not a part, is never written or dropped, and refuses the write (`unknown-record`).
    pub(crate) async fn parts_stored(
        &self,
        ids: &[String],
        part_type: &str,
        owner: &str,
    ) -> Result<Vec<StoredObject>, Refusal> {
        let mut out = Vec::new();
        for id in ids {
            let Some(oid) = object_id(id) else { continue };
            if let Some(object) = self.store.get(oid).await.map_err(|e| of_error(&e))? {
                let mine = object.content_type == part_type
                    && object
                        .index
                        .get(PART_OF)
                        .is_some_and(|o| o.iter().any(|v| v == owner));
                if !mine {
                    return Err(Refusal::saying(&kinds::UNKNOWN_RECORD, "unknown-record"));
                }
                out.push(object);
            }
        }
        Ok(out)
    }

    /// The parts `ids` of `composed` owned by `owner`, each with the parts it holds itself (read down to the depth of `kinds`, no further):
    /// what a plan needs to know before it replaces a list. A depth over the bound is refused (`part-too-deep`), never read on.
    pub(crate) fn parts_tree<'a>(
        &'a self,
        part_kinds: &'a PartKinds,
        composed: &'a Composed,
        ids: &'a [String],
        owner: &'a str,
        depth: usize,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<StoredTree>, Refusal>> + 'a>>
    {
        Box::pin(async move {
            if depth > part_kinds.max_depth() {
                return Err(Refusal::saying(&kinds::BAD_ARGUMENTS, "part-too-deep"));
            }
            let stored = self
                .parts_stored(ids, &composed.part.description().name, owner)
                .await?;
            let held = part_kinds.of_parent(&composed.part.description().name);
            let mut out = Vec::new();
            for object in stored {
                let mut tree = StoredTree::leaf(object);
                let this = record_id(tree.object.envelope.id);
                for child in held {
                    let below = fields_of(&tree.object.content)
                        .remove(&child.field)
                        .unwrap_or_default();
                    if below.is_empty() {
                        continue;
                    }
                    let list = self
                        .parts_tree(part_kinds, child, &below, &this, depth + 1)
                        .await?;
                    tree.children.insert(child.field.clone(), list);
                }
                out.push(tree);
            }
            Ok(out)
        })
    }

    /// Whether the (removed) object `part` was a part of `parent`: of a part kind of this scope's kind and owned by `parent`, as its last
    /// image in the log says. No image, or another kind or owner, is no part: it is never purged by the purge of `parent`.
    #[allow(clippy::field_reassign_with_default)] // `ActivityFilter` is non-exhaustive: it cannot be built with a literal here
    pub(super) async fn was_part_of(
        &self,
        part: ObjectId,
        parent: ObjectId,
    ) -> Result<bool, Refusal> {
        let scope = self.scope()?;
        let types: BTreeSet<String> = self
            .parts
            .of_parent(&scope.own)
            .iter()
            .map(|c| c.part.description().name.clone())
            .collect();
        let mut filter = fs_objects::ActivityFilter::default();
        filter.object = Some(part);
        let log = self
            .store
            .activities(&filter)
            .await
            .map_err(|e| of_error(&e))?;
        let owner = record_id(parent);
        Ok(log.iter().any(|a| {
            serde_json::from_value::<fs_objects::ChangeSet>(a.payload.clone()).is_ok_and(|set| {
                [set.after, set.before].into_iter().flatten().any(|o| {
                    types.contains(&o.content_type)
                        && o.index.get(PART_OF).is_some_and(|v| v.contains(&owner))
                })
            })
        }))
    }
}
