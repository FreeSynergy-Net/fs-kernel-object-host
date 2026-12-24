//! The owned parts a kind composes: which fields of which kind hold parts of their own, and how many.
//!
//! Pattern: Registry (built once from the hosted kinds, asked by the type name of the parent) + Value object (`PartLimits`, the ceilings
//! as data with a floor). A field is COMPOSED when it is `owned` and its target is a hosted kind that joined no word (`sets = []`):
//! such a part has no record door of its own, the parent's words write it and the parent's page shows it. An `owned` field whose target
//! has words (the older shape: records created one by one and listed by id) is NOT composed and behaves as before. Deviation: none.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fs_record_words::ResolvedKind;

use crate::HostedKind;
use crate::limits::{PART_DEPTH_DEFAULT, PART_DEPTH_HARD_MAX, PARTS_DEFAULT_MAX, PARTS_HARD_MAX};
use crate::text::TextFields;

/// Pattern: Value object - how many parts one owned field may hold: a default and the sheet's own numbers, under the hard floor.
#[derive(Clone, Debug)]
pub struct PartLimits {
    texts: TextFields,
    default_max: usize,
    depth: usize,
    own: BTreeMap<(String, String), usize>,
}

impl Default for PartLimits {
    fn default() -> Self {
        Self {
            texts: TextFields::default(),
            default_max: PARTS_DEFAULT_MAX,
            depth: PART_DEPTH_DEFAULT,
            own: BTreeMap::new(),
        }
    }
}

impl PartLimits {
    /// The text fields of the sheet ride with its ceilings: one hand-over at start (`handlers_with_parts`, `start_composed`).
    #[must_use]
    pub fn with_texts(mut self, texts: TextFields) -> Self {
        self.texts = texts;
        self
    }

    /// The text fields of the sheet.
    #[must_use]
    pub fn texts(&self) -> &TextFields {
        &self.texts
    }

    /// The sheet asks `max` parts for the owned field `field` of the kind of type `kind` (its `max_parts`). Zero or above
    /// [`PARTS_HARD_MAX`] is REFUSED, never clamped: the caller refuses the sheet with kind, field and key named.
    ///
    /// # Errors
    /// [`PartsOverCeiling`]: `max` is 0 or above the code ceiling.
    pub fn limiting(
        mut self,
        kind: &str,
        field: &str,
        max: usize,
    ) -> Result<Self, PartsOverCeiling> {
        if max == 0 || max > PARTS_HARD_MAX {
            return Err(PartsOverCeiling);
        }
        self.own.insert((kind.into(), field.into()), max);
        Ok(self)
    }

    /// The nesting depth the sheet asks for (`max_depth`). Above [`PART_DEPTH_HARD_MAX`] (or zero) it is REFUSED, never clamped: the
    /// caller refuses the sheet with the key named.
    ///
    /// # Errors
    /// [`DepthOverCeiling`]: `depth` is 0 or above the code ceiling.
    pub fn with_depth(mut self, depth: usize) -> Result<Self, DepthOverCeiling> {
        if depth == 0 || depth > PART_DEPTH_HARD_MAX {
            return Err(DepthOverCeiling);
        }
        self.depth = depth;
        Ok(self)
    }

    /// The most parts of `field` of `kind`: the sheet's number (already checked under [`PARTS_HARD_MAX`] by [`Self::limiting`]) or the default.
    #[must_use]
    pub fn max(&self, kind: &str, field: &str) -> usize {
        self.own
            .get(&(kind.to_owned(), field.to_owned()))
            .copied()
            .unwrap_or(self.default_max)
    }
}

/// A `max_parts` of zero or above the code ceiling [`PARTS_HARD_MAX`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartsOverCeiling;

/// A `max_depth` of zero or above the code ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepthOverCeiling;

/// One composed field: what the parent's words need to write and show its parts.
#[derive(Clone)]
pub struct Composed {
    /// The field of the parent.
    pub field: String,
    /// The part kind (its type is the target of the field).
    pub part: Arc<ResolvedKind>,
    /// The field takes several parts.
    pub multiple: bool,
    /// The parent needs at least one part.
    pub required: bool,
    /// The field is written only by the native words of the module (route B), never by the shared create/update.
    pub read_only: bool,
    /// The most parts (the sheet's `max_parts` under the floor).
    pub max: usize,
}

/// Pattern: Registry - the composed fields of every hosted kind, by the type name of the parent.
#[derive(Clone)]
pub struct PartKinds {
    by_parent: BTreeMap<String, Vec<Composed>>,
    part_types: BTreeSet<String>,
    max_depth: usize,
}

impl Default for PartKinds {
    fn default() -> Self {
        Self::none()
    }
}

impl PartKinds {
    /// No composed field: every owned field behaves as it always did.
    #[must_use]
    pub fn none() -> Self {
        Self {
            by_parent: BTreeMap::new(),
            part_types: BTreeSet::new(),
            max_depth: PART_DEPTH_DEFAULT,
        }
    }

    /// The composed fields of `kinds`, with the numbers of `limits`.
    #[must_use]
    pub fn of(kinds: &[HostedKind], limits: &PartLimits) -> Self {
        let mut out = Self::none();
        out.max_depth = limits.depth;
        for hosted in kinds {
            let description = hosted.kind.description();
            for field in hosted.kind.owned_fields() {
                let Some(described) = description.find_field(field) else {
                    continue;
                };
                let part = kinds.iter().find(|k| {
                    k.kind.description().name == described.target && k.kind.words().next().is_none()
                });
                let Some(part) = part else { continue };
                out.part_types.insert(described.target.clone());
                out.by_parent
                    .entry(description.name.clone())
                    .or_default()
                    .push(Composed {
                        field: field.clone(),
                        part: Arc::clone(&part.kind),
                        multiple: described.multiple,
                        required: described.required,
                        read_only: described.read_only,
                        max: limits.max(&description.name, field),
                    });
            }
        }
        out
    }

    /// The composed fields of the kind of type `parent` (none for a kind without any).
    #[must_use]
    pub fn of_parent(&self, parent: &str) -> &[Composed] {
        self.by_parent.get(parent).map_or(&[], Vec::as_slice)
    }

    /// The first `secret` field found at a NESTED position (a part kind held by a part), as `Parent.field.secret-field`: a nested secret is
    /// refused at start (no cut names the floor for it yet), and the path, never a value, is what the refusal names.
    #[must_use]
    pub fn nested_secret(&self) -> Option<String> {
        for (parent, list) in &self.by_parent {
            if !self.part_types.contains(parent) {
                continue;
            }
            for c in list {
                let description = c.part.description();
                if let Some(secret) = description
                    .fields
                    .iter()
                    .find(|f| f.basic == fs_kernel_types::BasicType::Secret)
                {
                    return Some(format!("{parent}.{}.{}", c.field, secret.name));
                }
            }
        }
        None
    }

    /// How deep parts may nest (a top-level part is depth 1).
    #[must_use]
    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// The same registry read down to the code ceiling of the depth: a stored tree is found whatever bound the sheet has now (a bound that
    /// was lowered after it was written must not hide parts from a removal).
    #[must_use]
    pub(crate) fn at_ceiling(&self) -> Self {
        let mut kinds = self.clone();
        kinds.max_depth = PART_DEPTH_HARD_MAX;
        kinds
    }

    /// The depth bound of a registry built by hand (rows of the plan).
    #[cfg(test)]
    pub(crate) fn with_depth_for_tests(mut self, depth: usize) -> Self {
        self.max_depth = depth;
        self
    }

    /// A registry with one composed field more (rows of the plan).
    #[cfg(test)]
    pub(crate) fn with_parent(mut self, parent: &str, composed: Composed) -> Self {
        self.part_types
            .insert(composed.part.description().name.clone());
        self.by_parent
            .entry(parent.to_owned())
            .or_default()
            .push(composed);
        self
    }

    /// Whether the type `name` is the part kind of some parent: it has no record door of its own.
    #[must_use]
    pub fn is_part_type(&self, name: &str) -> bool {
        self.part_types.contains(name)
    }
}
