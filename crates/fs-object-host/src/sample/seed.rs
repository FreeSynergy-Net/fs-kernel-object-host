//! The sample step of the start: the records of `samples.toml` made through the unit of work, all or none.
//!
//! Pattern: Template Method step over the ordinary write path - each record is checked as a create is (`checked_fields` under the strict
//! lock, `require_complete`, the parts through their parent) and written by the one unit (`create_with_parts`), as the sample person's
//! record, under a stable id and marked as a sample row. No second write path. Deviation: the conditions of a kind's rules (`ask` of
//! the shared create) are NOT run: they need a stamped command of a connection, and a stamp is the door's alone (card).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::path::Path;
use std::sync::Arc;

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_types::BasicType;
use fs_record_words::{Fields, ReadOnly, ResolvedKind, checked_fields, require_complete};

use super::read::{SampleRecord, SampleSet};
use super::{Sampling, confined_sample_file};
use crate::limits::{SAMPLE_BLOB_MAX, reason};
use crate::start::problem;
use crate::text::{TextEdit, TextMap, TextPlan, TextRefusal, codec};
use crate::{HostedKind, ObjectHost, StartProblem};

/// The representative value of the map the plan holds for `field`.
fn plan_text(plan: &TextPlan, field: &str) -> Option<String> {
    plan.map_of(field)
        .and_then(codec::representative)
        .map(str::to_owned)
}

/// The folder of the files the records name, inside the package.
const FILES: &str = "samples";

fn refused(record: &SampleRecord, why: &Refusal) -> StartProblem {
    problem(
        reason::SAMPLE_REFUSED,
        &record.kind,
        &format!("{}: {}", record.name, why.detail()),
    )
}

/// The target type of a reference field that names a person (a fact of the standard; the sheet says the target of each field).
const PERSON_TARGET: &str = "Person";

/// `fields` with every reference to a person turned into the id of the sample person it names.
/// A person that is not a sample person of the set (a real account, an id, a typo) is refused: a sample never speaks for a real person.
fn with_sample_people(
    kind: &ResolvedKind,
    fields: &Fields,
    set: &SampleSet,
    sampling: &Sampling,
    record: &SampleRecord,
) -> Result<Fields, StartProblem> {
    let mut out = fields.clone();
    for (name, texts) in &mut out {
        let names_person = kind
            .description()
            .find_field(name)
            .is_some_and(|f| f.basic == BasicType::Reference && f.target == PERSON_TARGET);
        if !names_person {
            continue;
        }
        for text in texts.iter_mut() {
            let id = set
                .people
                .contains(text)
                .then(|| sampling.person_id(text))
                .flatten()
                .ok_or_else(|| {
                    problem(
                        reason::SAMPLE_PERSON,
                        &record.kind,
                        &format!("{}.{name}", record.name),
                    )
                })?;
            *text = format!("urn:uuid:{id}");
        }
    }
    Ok(out)
}

/// The first field of `fields` that is a `secret` of `kind`.
fn secret_in(kind: &ResolvedKind, fields: &Fields) -> bool {
    fields.keys().any(|name| {
        kind.description()
            .find_field(name)
            .is_some_and(|f| f.basic == BasicType::Secret)
    })
}

impl ObjectHost {
    /// Makes the records of `set` of the module `module` (its package is the folder `package`) in this host's store.
    ///
    /// # Errors
    /// [`StartProblem`] (`host.sample.*`): the first record that the checks of a write refuse, a kind the module does not have, a name
    /// that is not inside `samples/`, a file over the ceiling, or a file at all (`host.sample.blob-not-yet`: the byte store is not
    /// there yet). The caller drops the store: nothing is left half-filled.
    pub(crate) fn seed(
        &self,
        module: &str,
        package: &Path,
        set: &SampleSet,
    ) -> Result<(), StartProblem> {
        if let Some(source) = set
            .source
            .as_ref()
            .filter(|s| **s != format!("{module}.sample"))
        {
            return Err(problem(reason::SAMPLE_SOURCE, "", source));
        }
        for record in &set.records {
            Self::hosted_of(self.hosted(), record)?;
            Self::files_of(package, record)?;
        }
        let sampling = Arc::new(Sampling::new(module));
        for record in &set.records {
            let hosted = Self::hosted_of(self.hosted(), record)?;
            self.create_sample(&sampling, set, hosted, record)?;
        }
        Ok(())
    }

    fn hosted_of<'a>(
        all: &'a [HostedKind],
        record: &SampleRecord,
    ) -> Result<&'a HostedKind, StartProblem> {
        all.iter()
            .find(|h| h.key == record.kind)
            .ok_or_else(|| problem(reason::SAMPLE_UNKNOWN_KIND, &record.kind, &record.name))
    }

    /// Every file a record names is inside `samples/` and under the ceiling; then, as the bytes cannot be stored yet, it is refused.
    fn files_of(package: &Path, record: &SampleRecord) -> Result<(), StartProblem> {
        for (_, file) in &record.files {
            confined_sample_file(&package.join(FILES), file, SAMPLE_BLOB_MAX)?;
        }
        match record.files.first() {
            Some((field, _)) => Err(problem(
                reason::SAMPLE_BLOB_NOT_YET,
                &record.kind,
                &format!("{}.{field}", record.name),
            )),
            None => Ok(()),
        }
    }

    /// The fields of the record with every text field made ONE representative value (what the shared checks read) and the plan of its
    /// maps: a table `{ en, de }` and a plain string go through the same edge parser as a door write. A table on any other field is refused.
    fn texts_of(
        &self,
        hosted: &HostedKind,
        record: &SampleRecord,
    ) -> Result<(Fields, TextPlan), StartProblem> {
        let object = &hosted.kind.description().name;
        let texts = self.text_fields();
        let refused_text = |why: TextRefusal| {
            problem(
                reason::SAMPLE_REFUSED,
                &record.kind,
                &format!("{}: {}", record.name, why.detail()),
            )
        };
        let mut fields = record.fields.clone();
        let mut plan = TextPlan::default();
        for (field, table) in &record.tables {
            let found = texts.find(object, field).ok_or_else(|| {
                problem(
                    reason::SAMPLE_VALUE,
                    &record.kind,
                    &format!("{}.{field}", record.name),
                )
            })?;
            let map = TextEdit::of_table(found.kind, found.limits, table)
                .and_then(|edit| edit.apply(&TextMap::default()))
                .map_err(refused_text)?;
            plan = plan.with(field, map);
        }
        for found in texts.of_type(object) {
            let Some(text) = fields.get(&found.field).and_then(|v| v.first()).cloned() else {
                continue;
            };
            if record.tables.iter().any(|(f, _)| *f == found.field) {
                continue;
            }
            let map = TextEdit::parse(found.kind, found.limits, &[(None, text.as_str())])
                .and_then(|edit| edit.apply(&TextMap::default()))
                .map_err(refused_text)?;
            plan = plan.with(&found.field, map);
        }
        for (field, _) in &record.tables {
            if let Some(text) = plan_text(&plan, field) {
                fields.insert(field.clone(), vec![text]);
            }
        }
        Ok((fields, plan))
    }

    fn create_sample(
        &self,
        sampling: &Arc<Sampling>,
        set: &SampleSet,
        hosted: &HostedKind,
        record: &SampleRecord,
    ) -> Result<(), StartProblem> {
        let kind = &hosted.kind;
        let (fields, plan) = self.texts_of(hosted, record)?;
        let unit = self
            .sample_unit(Arc::clone(sampling))
            .texted(plan)
            .scoped(kind);
        let composed = self.part_kinds().of_parent(&kind.description().name);
        let secret = |problem_of: &str| problem(reason::SAMPLE_SECRET, &record.kind, problem_of);
        if secret_in(kind, &fields) {
            return Err(secret(&record.name));
        }
        let parts: Vec<(String, Fields)> = record
            .parts
            .iter()
            .map(|(field, values)| {
                let part = composed.iter().find(|c| c.field == *field);
                match part {
                    Some(c) => with_sample_people(&c.part, values, set, sampling, record)
                        .map(|v| (field.clone(), v)),
                    None => Ok((field.clone(), values.clone())),
                }
            })
            .collect::<Result<_, _>>()?;
        for (field, values) in &record.parts {
            let part = composed.iter().find(|c| c.field == *field).ok_or_else(|| {
                problem(
                    reason::SAMPLE_VALUE,
                    &record.kind,
                    &format!("{}.{field}", record.name),
                )
            })?;
            if secret_in(&part.part, values) {
                return Err(secret(&format!("{}.{field}", record.name)));
            }
        }
        if composed.iter().any(|c| fields.contains_key(&c.field)) {
            return Err(problem(reason::SAMPLE_VALUE, &record.kind, &record.name));
        }
        // ONLY here (a private step of the sample start, reachable from no word of the door) a read-only field may be set once: the
        // sample rows of a hybrid module have read-only link fields (author, context, sent) that only its natives write. Types,
        // `require_complete` and the secret floor stay; a person is only a sample person of this set.
        let named = with_sample_people(kind, &fields, set, sampling, record)?;
        let checked = checked_fields(kind, &named, ReadOnly::OnceStored)
            .map_err(|why| refused(record, &why))?;
        // A composed field is filled by its parts when the parent is written (the plan puts their ids in); the whole state is asked
        // with a stand-in for it, and the plan itself refuses a required field with no part.
        let mut whole = checked.clone();
        for c in composed {
            if record.parts.iter().any(|(field, _)| *field == c.field) {
                whole.insert(c.field.clone(), vec![String::from("part")]);
            }
        }
        require_complete(kind, &whole).map_err(|why| refused(record, &why))?;
        sampling.begin(&hosted.key, &record.name);
        futures_executor::block_on(unit.create_with_parts(checked, parts))
            .map(|_| ())
            .map_err(|why| refused(record, &why))
    }
}
