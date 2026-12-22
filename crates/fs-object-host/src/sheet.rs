//! The kind sheet of a module, read from the files it ships (`catalog/commands.json`, `catalog/forms.json`).
//!
//! Pattern: Adapter behind a Port (`SheetSource` is the port; [`JsonSheet`] is the adapter over the emitted JSON). The typed reader
//! of `fs-kernel-module` gives the kinds, their sets, names, owned parts and rules; what it does not expose yet (the resolved
//! `fields` of a kind) is read from the same text as plain JSON (Tolerant Reader). A later `read_sheet` of `fs-kernel-module`
//! replaces this adapter, not the port. Deviation: none.

use fs_kernel_interfaces::function_sets::FunctionSets;
use fs_kernel_module::{DeclaredKind, read_kinds, read_rights};
use fs_record_words::ResolvedKind;
use fs_types::{CheckedName as _, DimensionName, FieldDescription, PartName, TypeDescription};
use serde_json::Value;

use crate::limits::reason;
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
    pub(crate) commands: String,
    forms: String,
}

impl JsonSheet {
    /// The sheet of module `program` from the text of its `commands.json` and `forms.json`.
    #[must_use]
    pub fn new(program: &str, commands: &str, forms: &str) -> Self {
        Self {
            program: program.into(),
            commands: commands.into(),
            forms: forms.into(),
        }
    }
}

fn bad(says: &'static str, kind: &str, detail: &str) -> StartProblem {
    problem(says, kind, detail)
}

impl JsonSheet {
    /// Every parameter the sheet declares for a command, by command key and path (a hybrid module hands the ones of its native words to
    /// the start check, [`crate::Natives::of`]). Text that is not the emitted JSON gives none: the kinds of the sheet refuse it first.
    #[must_use]
    pub fn declared_params(&self) -> Vec<DeclaredParam> {
        let Ok(sheet) = serde_json::from_str::<Value>(&self.commands) else {
            return Vec::new();
        };
        let commands = sheet.get("commands").and_then(Value::as_array);
        commands
            .into_iter()
            .flatten()
            .filter_map(|c| Some((c.get("capability")?.as_str()?, c.get("params")?.as_array()?)))
            .flat_map(|(key, params)| {
                params.iter().filter_map(move |p| {
                    Some(DeclaredParam {
                        key: key.into(),
                        path: p.get("path")?.as_str()?.into(),
                    })
                })
            })
            .collect()
    }

    /// The ceilings the sheet sets for its owned parts: `max_parts` on a field of a kind (data; the host holds a floor no sheet lifts).
    /// Text that is not the emitted JSON gives the defaults: the kinds of the sheet refuse it first.
    #[must_use]
    pub fn part_limits(&self) -> PartLimits {
        let mut limits = PartLimits::default().with_texts(TextFields::of(self.text_fields()));
        let Ok(sheet) = serde_json::from_str::<Value>(&self.commands) else {
            return limits;
        };
        for kind in sheet
            .get("kinds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let object = kind
                .get("object")
                .and_then(Value::as_str)
                .unwrap_or_default();
            for field in kind
                .get("fields")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let name = field
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let max = field.get("max_parts").and_then(Value::as_u64);
                if let Some(max) = max.and_then(|m| usize::try_from(m).ok()) {
                    limits = limits.limiting(object, name, max);
                }
            }
        }
        limits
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
        read_rights(&self.commands).map_err(|e| bad("host.sheet.rights", "", &e.to_string()))
    }

    fn kinds(&self) -> Result<Vec<HostedKind>, StartProblem> {
        let declared =
            read_kinds(&self.commands).map_err(|e| bad("host.sheet.kinds", "", &e.to_string()))?;
        let root: Value = serde_json::from_str(&self.commands)
            .map_err(|e| bad("host.sheet.json", "", &e.to_string()))?;
        let raw = root
            .get("kinds")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let forms = self.forms_value()?;
        let sets = FunctionSets::shipped();
        let mut hosted = Vec::new();
        for kind in &declared {
            let key = kind.kind.to_string();
            let entry = raw
                .iter()
                .find(|e| e.get("kind").and_then(Value::as_str) == Some(key.as_str()))
                .ok_or_else(|| bad("host.sheet.no-entry", &key, "the kind has no entry"))?;
            let resolved = resolved_of(&self.program, kind, entry, &sets, &key)?;
            hosted.push(HostedKind {
                key: key.clone(),
                kind: std::sync::Arc::new(resolved),
                forms: forms_of(&forms, entry),
            });
        }
        Ok(hosted)
    }
}

/// The forms that list the type of `entry` (`type` of the form is the type name).
fn forms_of(forms: &Value, entry: &Value) -> Vec<String> {
    let object = entry
        .get("object")
        .and_then(Value::as_str)
        .unwrap_or_default();
    forms
        .as_array()
        .map(|all| {
            all.iter()
                .filter(|f| f.get("type").and_then(Value::as_str) == Some(object))
                .filter_map(|f| {
                    let name = f.get("name").and_then(Value::as_str)?;
                    let version = f.get("version").and_then(Value::as_str)?;
                    Some(format!("{name}@{version}"))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn resolved_of(
    program: &str,
    kind: &DeclaredKind,
    entry: &Value,
    sets: &FunctionSets,
    key: &str,
) -> Result<ResolvedKind, StartProblem> {
    let object = kind
        .object
        .as_ref()
        .map(ToString::to_string)
        .ok_or_else(|| bad("host.sheet.no-object", key, "the kind names no type"))?;
    let text = |name: &str| entry.get(name).and_then(Value::as_str).unwrap_or_default();
    let mut description = TypeDescription::new(&object, program, text("standard"), text("label"));
    for field in entry
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        description = description.field(field_of(field, key)?);
    }
    // Fail loud: a host whose standard dimension registry does not build must not start (measure fields need it).
    let mut resolved = ResolvedKind::try_new(description)
        .map_err(|e| bad("host.sheet.dimensions", key, &e.to_string()))?;
    for word in words_of(kind, sets) {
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

/// The write words the kind joined: the functions of its sets, less what it declares absent. A word the host has no object for (a
/// read word) is left to the read door.
fn words_of(kind: &DeclaredKind, sets: &FunctionSets) -> Vec<String> {
    let written: Vec<String> = crate::shipped_words()
        .iter()
        .map(|w| w.key().to_owned())
        .collect();
    let mut words = std::collections::BTreeSet::new();
    for set in &kind.sets {
        for function in sets.functions_of(&set.name, set.version) {
            words.insert(function.word.clone());
        }
    }
    words
        .into_iter()
        .filter(|w| written.contains(w) && !kind.absent.iter().any(|a| &a.function == w))
        .collect()
}

fn field_of(field: &Value, key: &str) -> Result<FieldDescription, StartProblem> {
    let name = field
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let word = field
        .get("basic")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if crate::text::floor::is_secret_text(field) {
        return Err(bad(reason::TEXT_SECRET, key, name));
    }
    if name.contains(crate::limits::TEXT_KEY_SEP) {
        return Err(bad(reason::FIELD_NAME_SEPARATOR, key, name));
    }
    let basic = basic_of_word(word).ok_or_else(|| {
        bad(
            "host.sheet.basic",
            key,
            &format!("field {name}: unknown basic type {word}"),
        )
    })?;
    let flag = |f: &str| field.get(f).and_then(Value::as_bool).unwrap_or(false);
    let mut out = FieldDescription::new(name, basic);
    if flag("required") {
        out = out.required();
    }
    if flag("multiple") {
        out = out.multiple();
    }
    if flag("read_only") {
        out = out.read_only();
    }
    // The allowed keys of a `choice` field are part of the sheet; a field read without them would not know its own list.
    if let Some(keys) = field.get("choices").and_then(Value::as_array) {
        let keys: Vec<&str> = keys.iter().filter_map(Value::as_str).collect();
        out = out.choices(&keys);
    }
    if let Some(label) = field.get("label").and_then(Value::as_str) {
        out = out.label(label);
    }
    if let Some(target) = field.get("target").and_then(Value::as_str) {
        out = out.target(target);
    }
    if let Some(dimension) = field.get("dimension").and_then(Value::as_str) {
        let dimension = DimensionName::parse(dimension)
            .map_err(|e| bad("host.sheet.dimension", key, &e.to_string()))?;
        out = out.dimension(dimension);
    }
    Ok(out)
}
