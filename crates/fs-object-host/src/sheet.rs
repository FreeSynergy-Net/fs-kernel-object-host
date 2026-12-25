//! The kind sheet of a module, read from the files it ships (`catalog/commands.json`, `catalog/forms.json`).
//!
//! Pattern: Adapter behind a Port (`SheetSource` is the port; [`JsonSheet`] is the adapter over the ONE typed `ModuleCatalog` of
//! `fs-kernel-module`, parsed once). Nothing here reads `commands.json` as plain JSON any more. Deviation: none.

use fs_kernel_interfaces::function_sets::FunctionSets;
use fs_kernel_module::{CatalogField, CatalogKind, DeclaredKind, ModuleCatalog};
use std::collections::BTreeSet;

use fs_kernel_types::{CheckedName as _, FieldDescription, PartName, TypeDescription};
use fs_record_words::ResolvedKind;
use serde_json::Value;

use crate::limits::{PARTS_HARD_MAX, reason};
use crate::start::problem;
use crate::text::TextFields;
use crate::text::sheet_words::basic_of_word;
use crate::{DeclaredParam, HostedKind, PartLimits, StartProblem};

/// Pattern: Port - where the kinds a host serves come from.
pub trait SheetSource {
    /// The kinds the sheet describes, ready to host.
    ///
    /// # Errors
    /// [`StartProblem`]: the sheet is not whole (fail closed: the host does not start on a half-read sheet).
    fn kinds(&self) -> Result<Vec<HostedKind>, StartProblem>;

    /// The NAME of the rights rule the sheet asks for; `None`: it names none (then the host does not start).
    ///
    /// # Errors
    /// [`StartProblem`]: the sheet cannot be read.
    fn rights_name(&self) -> Result<Option<String>, StartProblem>;
}

/// The adapter over the emitted files of one module.
pub struct JsonSheet {
    program: String,
    pub(crate) catalog: ModuleCatalog,
    forms: String,
}

impl JsonSheet {
    /// The sheet of module `program` from the text of its `commands.json` (read once, strictly, by the typed catalog) and `forms.json`.
    ///
    /// # Errors
    /// `host.sheet.json`: the text is no catalog of a shape this host knows (the code and the path of the field, never a value).
    pub fn parse(program: &str, commands: &str, forms: &str) -> Result<Self, StartProblem> {
        let catalog = ModuleCatalog::parse(commands)
            .map_err(|e| bad("host.sheet.json", "", &e.to_string()))?;
        Ok(Self {
            program: program.into(),
            catalog,
            forms: forms.into(),
        })
    }
}

fn bad(says: &'static str, kind: &str, detail: &str) -> StartProblem {
    problem(says, kind, detail)
}

/// A checked count of the sheet as the machine's number. One that does not fit is REFUSED naming kind, field and key, never skipped.
pub(crate) fn count_of(
    count: Option<fs_kernel_module::LimitCount>,
    kind: &str,
    field: &str,
    key: &str,
) -> Result<Option<usize>, StartProblem> {
    count
        .map(|n| {
            usize::try_from(n.get()).map_err(|_| {
                bad(
                    reason::BOUND_UNREADABLE,
                    kind,
                    &format!(
                        "{field}: {key} {} does not fit the machine's number",
                        n.get()
                    ),
                )
            })
        })
        .transpose()
}

impl JsonSheet {
    /// Every parameter the sheet declares for a command, by command key and path (a hybrid module hands the ones of its native words to
    /// the start check, [`crate::Natives::of`]).
    #[must_use]
    pub fn declared_params(&self) -> Vec<DeclaredParam> {
        self.catalog
            .commands
            .iter()
            .flat_map(|c| {
                c.params.iter().map(|p| DeclaredParam {
                    key: c.capability.to_string(),
                    path: p.path.to_string(),
                })
            })
            .collect()
    }

    /// The stricter audience a sheet line asks for, by command key: `human_only` or `seat_only` of the catalog command. A native word
    /// takes it (see `NativeParts::completed`); it never takes a looser one than the shared-word audience.
    #[must_use]
    pub(crate) fn caller_limits(&self) -> Vec<(String, fs_kernel_module::CallerLimit)> {
        self.catalog
            .commands
            .iter()
            .filter_map(|c| c.limit.map(|l| (c.capability.to_string(), l)))
            .collect()
    }

    /// The words the sheet declares that are neither a read of the host (`reads`) nor a shared word of a kind (`shared`): the ones a
    /// native has to answer. A word nobody answers is no silent no-op (see `NativeParts::completed`).
    #[must_use]
    pub(crate) fn native_words(&self, shared: &[String]) -> Vec<crate::NativeWord> {
        self.catalog
            .commands
            .iter()
            .filter(|c| c.reads.is_none() && !shared.contains(&c.capability.to_string()))
            .map(|c| {
                crate::NativeWord::new(
                    &c.capability.to_string(),
                    &c.object.to_string(),
                    &c.activity.to_string(),
                )
            })
            .collect()
    }

    /// The ceilings the sheet sets for its owned parts: `max_parts` on a field of a kind (data). A `max_parts` of zero or above the code ceiling
    /// is REFUSED, never clamped.
    ///
    /// # Errors
    /// [`StartProblem`] `host.sheet.part-bound-over-ceiling`, naming kind, field and key.
    pub fn part_limits(&self) -> Result<PartLimits, StartProblem> {
        let mut limits = PartLimits::default().with_texts(TextFields::of(self.text_fields()?));
        for kind in &self.catalog.kinds {
            let object = kind
                .object
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            for field in &kind.fields {
                let name = field.name.to_string();
                if let Some(max) = count_of(field.max_parts, &object, &name, "max_parts")? {
                    limits = limits.limiting(&object, &name, max).map_err(|_| {
                        bad(
                            reason::PART_BOUND_OVER_CEILING,
                            &object,
                            &format!(
                                "field {name}: max_parts {max} is 0 or above {PARTS_HARD_MAX}"
                            ),
                        )
                    })?;
                }
            }
        }
        Ok(limits)
    }

    /// The forms of the sheet. Empty text is a module with no `forms.json` (allowed: no forms); text that does not parse is NO START,
    /// with the reason word (the shell prints it), never a silent "no forms".
    fn forms_value(&self) -> Result<Value, StartProblem> {
        if self.forms.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&self.forms)
            .map_err(|e| bad(reason::FORMS_UNREADABLE, "", &e.to_string()))
    }
}

impl SheetSource for JsonSheet {
    fn rights_name(&self) -> Result<Option<String>, StartProblem> {
        Ok(self.catalog.rights.as_ref().map(ToString::to_string))
    }

    fn kinds(&self) -> Result<Vec<HostedKind>, StartProblem> {
        let declared = self.catalog.declared_kinds();
        let forms = self.forms_value()?;
        let sets = FunctionSets::shipped();
        let own: BTreeSet<String> = self
            .catalog
            .commands
            .iter()
            .map(|c| c.capability.to_string())
            .collect();
        let mut hosted = Vec::new();
        for (kind, entry) in declared.iter().zip(&self.catalog.kinds) {
            let key = kind.kind.to_string();
            let resolved = resolved_of(&self.program, kind, entry, &sets, &key, &own)?;
            hosted.push(HostedKind {
                key: key.clone(),
                kind: std::sync::Arc::new(resolved),
                forms: crate::form_entries::forms_of(&forms, entry),
            });
        }
        Ok(hosted)
    }
}

fn resolved_of(
    program: &str,
    kind: &DeclaredKind,
    entry: &CatalogKind,
    sets: &FunctionSets,
    key: &str,
    own: &BTreeSet<String>,
) -> Result<ResolvedKind, StartProblem> {
    let object = kind
        .object
        .as_ref()
        .map(ToString::to_string)
        .ok_or_else(|| bad("host.sheet.no-object", key, "the kind names no type"))?;
    let standard = entry
        .standard
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    let label = entry
        .label
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    let mut description = TypeDescription::new(&object, program, &standard, &label);
    for field in &entry.fields {
        description = description.field(field_of(field, key)?);
    }
    // Fail loud: a host whose standard dimension registry does not build must not start (measure fields need it).
    let mut resolved = ResolvedKind::try_new(description)
        .map_err(|e| bad("host.sheet.dimensions", key, &e.to_string()))?;
    for word in crate::sheet_words::words_of(kind, sets, key, own) {
        resolved = resolved.joining(&word);
    }
    for rule in &kind.rules {
        resolved = resolved.ruling(rule.word.as_str(), rule.spec.clone(), &rule.says);
    }
    for part in &kind.owned {
        resolved = resolved.owning(part.as_str());
    }
    if let Some(names) = &kind.names {
        let field =
            PartName::parse(names).map_err(|e| bad("host.sheet.names", key, &e.to_string()))?;
        resolved = resolved
            .naming(field)
            .map_err(|f| bad("host.sheet.names", key, &format!("no field {}", f.as_str())))?;
    }
    Ok(resolved)
}

fn field_of(field: &CatalogField, key: &str) -> Result<FieldDescription, StartProblem> {
    let name = field.name.to_string();
    let word = field.basic.word();
    if crate::text::floor::is_secret_text(field) {
        return Err(bad(reason::TEXT_SECRET, key, &name));
    }
    let basic = basic_of_word(word).ok_or_else(|| {
        bad(
            "host.sheet.basic",
            key,
            &format!("field {name}: unknown basic type {word}"),
        )
    })?;
    let mut out = FieldDescription::new(&name, basic);
    if field.required {
        out = out.required();
    }
    if field.multiple {
        out = out.multiple();
    }
    if field.read_only {
        out = out.read_only();
    }
    // The allowed keys of a `choice` field are part of the sheet; a field read without them would not know its own list.
    if !field.choices.is_empty() {
        let keys: Vec<String> = field.choices.iter().map(ToString::to_string).collect();
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        out = out.choices(&keys);
    }
    out = out.label(&field.label.to_string());
    if let Some(target) = &field.target {
        out = out.target(&target.to_string());
    }
    if let Some(dimension) = &field.dimension {
        out = out.dimension(dimension.clone());
    }
    Ok(out)
}
