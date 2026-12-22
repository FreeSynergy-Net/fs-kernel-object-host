//! The owned parts a kind composes: which fields of which kind hold parts of their own, and how many.
//!
//! Pattern: Registry (built once from the hosted kinds, asked by the type name of the parent) + Value object (`PartLimits`, the ceilings
//! as data with a floor). A field is COMPOSED when it is `owned` and its target is a hosted kind that joined no word (`sets = []`):
//! such a part has no record door of its own, the parent's words write it and the parent's page shows it. An `owned` field whose target
//! has words (the older shape: records created one by one and listed by id) is NOT composed and behaves as before. Deviation: none.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fs_record_words::ResolvedKind;
use fs_types::{BasicRules, Dimensions, UcumTable};

use crate::HostedKind;
use crate::limits::{PARTS_DEFAULT_MAX, PARTS_HARD_MAX};

/// Pattern: Value object - how many parts one owned field may hold: a default and the sheet's own numbers, under the hard floor.
#[derive(Clone, Debug)]
pub struct PartLimits {
    default_max: usize,
    own: BTreeMap<(String, String), usize>,
}

impl Default for PartLimits {
    fn default() -> Self {
        Self {
            default_max: PARTS_DEFAULT_MAX,
            own: BTreeMap::new(),
        }
    }
}

impl PartLimits {
    /// The sheet asks `max` parts for the owned field `field` of the kind of type `kind` (its `max_parts`).
    #[must_use]
    pub fn limiting(mut self, kind: &str, field: &str, max: usize) -> Self {
        self.own.insert((kind.into(), field.into()), max);
        self
    }

    /// The most parts of `field` of `kind`: the sheet's number or the default, never above [`PARTS_HARD_MAX`].
    #[must_use]
    pub fn max(&self, kind: &str, field: &str) -> usize {
        let asked = self
            .own
            .get(&(kind.to_owned(), field.to_owned()))
            .copied()
            .unwrap_or(self.default_max);
        asked.min(PARTS_HARD_MAX)
    }
}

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
    basic: Arc<BasicRules>,
}

fn standard_rules() -> Arc<BasicRules> {
    let plain = BasicRules::standard();
    // Fail closed like the kinds do: rules without the dimension registry refuse every measure with a dimension.
    Arc::new(
        Dimensions::standard(&UcumTable)
            .map(|d| BasicRules::standard().with_dimensions(d))
            .unwrap_or(plain),
    )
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
            basic: standard_rules(),
        }
    }

    /// The composed fields of `kinds`, with the numbers of `limits`.
    #[must_use]
    pub fn of(kinds: &[HostedKind], limits: &PartLimits) -> Self {
        let mut out = Self::none();
        for hosted in kinds {
            let description = hosted.kind.description();
            for field in hosted.kind.owned_fields() {
                let Some(described) = description.find_field(field) else {
                    continue;
                };
                let part = kinds.iter().find(|k| {
                    k.kind.description().name == described.target
                        && described.target != description.name
                        && k.kind.words().next().is_none()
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

    /// Whether the type `name` is the part kind of some parent: it has no record door of its own.
    #[must_use]
    pub fn is_part_type(&self, name: &str) -> bool {
        self.part_types.contains(name)
    }

    pub(crate) fn basic(&self) -> &BasicRules {
        &self.basic
    }
}
