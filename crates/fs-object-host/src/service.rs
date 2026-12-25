//! The host as a module service: the shell of every module service starts it for the module named by `--module`.
//!
//! Pattern: Template Method hooks (`ModuleService`, `ServiceStart` of the shell) - the shell owns words, owner, socket, signals and
//! exit code; this adapter says only WHICH module (a name given at start) and how its parts are made: the sheet the module ships, the
//! rights rule the sheet names, the store in the module's data folder. A sheet that cannot be read, or names no rights rule, is no start
//! (fail closed). The sheet is trusted input only from a trusted place: the files are read through `fs-trusted-path` (system-owned
//! way, no link, not writable by others, a size cap), so a user cannot hand the host a sheet. Deviation: the module name is taken once at start and lives as long as the process (`ModuleName` holds a `'static` str).

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use fs_kernel_rights::RightsCatalog;
use fs_kernel_service_shell::{About, ModuleName, ModuleService, ServiceStart};
use fs_kernel_types::{BasicValue as _, PersonArt, PersonRef, Reference};
use fs_objects::{ObjectId, OpenOptions, Store, TursoStore};
use fs_rpc::PrivateDataDir;
use fs_rpc::ServerIdentity;
use fs_trusted_path::{FileRefusal, SystemPlaces, SystemRefusal};

use crate::limits::{SAMPLES_FILE_MAX, SHEET_FILE_MAX, reason};
use crate::sample::SampleSet;
use crate::sees::{CeilingLowering, GroupRights, NoGroups, NoLowering};
use crate::start::problem;
use crate::{
    HostRights, JsonSheet, ObjectHost, PartKinds, SheetSource, StartProblem, shipped_words,
};

/// Where the installed modules keep their sheets (`<module>/catalog/commands.json`): the DEFAULT, the place every installed module uses
/// (`/usr/libexec/freesynergy/modules/<name>/`). The program takes another folder with `--modules DIR`; it must still be a system place
/// (the trust check). Card: the Windows place (`Program Files\FreeSynergy\modules`).
pub const MODULES_DIR: &str = "/usr/libexec/freesynergy/modules";

/// The grammar of a module name (the same as the shell's `ModuleName`): no separator, no dot, nothing that is a path.
fn is_module_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The host of ONE module, whose sheet it reads.
pub struct HostService {
    pub(crate) module: &'static str,
    modules_dir: PathBuf,
    places: SystemPlaces,
    cap: u64,
    samples_cap: u64,
    lowering: Arc<dyn CeilingLowering>,
    pub(crate) natives: Option<Arc<dyn crate::NativeSource>>,
}

impl HostService {
    /// The service for module `name`, whose folder is under `modules_dir`. The name is kept for the life of the process.
    ///
    /// # Errors
    /// The name is no module name (1 to 40 bytes of `a-z`, `0-9`, `-`, as the shell's `ModuleName` allows): it never reaches a path.
    pub fn new(name: &str, modules_dir: PathBuf) -> io::Result<Self> {
        Self::build(name, modules_dir, SystemPlaces::standard())
    }

    /// The service for the SHEET KIT over a user's own checkout (`fs-object-host kit --checkout`): the folder `modules_dir/name` is the
    /// only place, owned by the user of the process (or the system) and not writable by anybody else, no link below it.
    ///
    /// Only for a read-only tool run (the kit uses an in-memory store and serves nothing); never for a service, which takes
    /// [`Self::new`]. The one caller is `kit::run_checkout`; a row (`tests/kit_checkout.rs`) holds that no other source file calls it.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn for_checkout(name: &str, modules_dir: PathBuf) -> io::Result<Self> {
        let root = modules_dir.join(name);
        Self::build(name, modules_dir, SystemPlaces::checkout(root))
    }

    /// [`Self::new`] with other system places (a test names its own folder as the system's; the real places are the default).
    /// Only with the `test-support` feature: no composition can hand the host a permissive place policy.
    ///
    /// # Errors
    /// As [`Self::new`].
    #[cfg(feature = "test-support")]
    pub fn with_places(name: &str, modules_dir: PathBuf, places: SystemPlaces) -> io::Result<Self> {
        Self::build(name, modules_dir, places)
    }

    fn build(name: &str, modules_dir: PathBuf, places: SystemPlaces) -> io::Result<Self> {
        if !is_module_name(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the module name is 1 to 40 bytes of a-z, 0-9 and hyphens",
            ));
        }
        Ok(Self {
            module: Box::leak(name.to_owned().into_boxed_str()),
            modules_dir,
            places,
            cap: SHEET_FILE_MAX,
            samples_cap: SAMPLES_FILE_MAX,
            lowering: Arc::new(NoLowering),
            natives: None,
        })
    }

    /// The same service with a LOWER ceiling for a sheet file: a bigger cap is clamped to [`SHEET_FILE_MAX`], so no caller can raise it.
    #[must_use]
    pub fn with_cap(mut self, cap: u64) -> Self {
        self.cap = cap.min(SHEET_FILE_MAX);
        self
    }

    /// The same service with a LOWER ceiling for `samples.toml`: a bigger cap is clamped to [`SAMPLES_FILE_MAX`], so no caller can raise it.
    #[must_use]
    pub fn with_samples_cap(mut self, cap: u64) -> Self {
        self.samples_cap = cap.min(SAMPLES_FILE_MAX);
        self
    }

    /// The same service under an instance setting that LOWERS the `ai_access` ceilings of the sheet (never raises them: A-3). The real
    /// adapter (the settings module's instance setting) is not released yet; a fake serves the rows.
    #[must_use]
    pub fn with_lowering(mut self, lowering: Arc<dyn CeilingLowering>) -> Self {
        self.lowering = lowering;
        self
    }

    /// The sample set the package ships (`<module>/samples.toml`): `Ok(None)` when there is none (the sample start is empty, as before).
    /// Read like a sheet file: through `fs-trusted-path`, bounded, from the same folder.
    fn sample_set(&self) -> Result<Option<SampleSet>, StartProblem> {
        const FILE: &str = "samples.toml";
        let folder = self.modules_dir.join(self.module);
        let bytes = self
            .places
            .read(&folder, &folder.join(FILE), self.samples_cap)
            .map_err(|refusal| match refusal {
                FileRefusal::TooLarge => {
                    problem(reason::SAMPLE_TOO_LARGE, FILE, "over the ceiling")
                }
                FileRefusal::ReadFailed => problem(reason::SAMPLE_UNREADABLE, FILE, "read-failed"),
                other => problem(reason::SAMPLE_NOT_TRUSTED, FILE, &other.to_string()),
            })?;
        let Some(bytes) = bytes else { return Ok(None) };
        let text = String::from_utf8(bytes)
            .map_err(|_| problem(reason::SAMPLE_UNREADABLE, FILE, "not-utf8"))?;
        SampleSet::parse(&text).map(Some)
    }

    /// The text of one sheet file: `Ok(None)` when there is no such file. Read from the very file that passed the place check, up to
    /// the ceiling (a bounded read, never the size from the metadata alone).
    fn catalog_text(&self, file: &str) -> Result<Option<String>, StartProblem> {
        let folder = self.modules_dir.join(self.module);
        let path = folder.join("catalog").join(file);
        let bytes =
            self.places
                .read(&folder, &path, self.cap)
                .map_err(|refusal| match refusal {
                    FileRefusal::TooLarge => problem(reason::TOO_LARGE, file, "over the ceiling"),
                    FileRefusal::ReadFailed => problem(reason::UNREADABLE, file, "read-failed"),
                    other => problem(reason::NOT_TRUSTED, file, &other.to_string()),
                })?;
        bytes
            .map(|b| {
                String::from_utf8(b).map_err(|_| problem(reason::UNREADABLE, file, "not-utf8"))
            })
            .transpose()
    }

    pub(crate) fn sheet(&self) -> Result<JsonSheet, StartProblem> {
        // The place of the whole folder is checked first, so a refused place says so also when a file is missing.
        self.places
            .check(&self.modules_dir.join(self.module))
            .map_err(|why: SystemRefusal| problem(reason::NOT_TRUSTED, "", &why.to_string()))?;
        let commands = self
            .catalog_text("commands.json")?
            .ok_or_else(|| problem(reason::MISSING, "commands.json", "no file"))?;
        // A missing `forms.json` is allowed (no forms); one that is there and does not parse is no start (see the sheet).
        let forms = self.catalog_text("forms.json")?.unwrap_or_default();
        JsonSheet::parse(self.module, &commands, &forms)
    }

    fn parts(&self, store: Arc<dyn Store>, owner: &PersonRef) -> io::Result<ObjectHost> {
        self.parts_with(store, owner, Arc::new(NoGroups))
    }

    /// The host over `store`, asking `groups` for group membership (the rights of the group module; a fake for the kit).
    pub(crate) fn parts_with(
        &self,
        store: Arc<dyn Store>,
        owner: &PersonRef,
        groups: Arc<dyn GroupRights>,
    ) -> io::Result<ObjectHost> {
        let sheet = self.sheet().map_err(unusable)?;
        let kinds = sheet.kinds().map_err(unusable)?;
        let rights_name = sheet
            .rights_name()
            .map_err(unusable)?
            .ok_or_else(|| io::Error::other("the sheet names no rights rule"))?;
        let rights =
            HostRights::named(&rights_name, &RightsCatalog::standard(), owner).map_err(unusable)?;
        // The sheet's `sees` and `ai_access` are read and checked here, always: a sheet with no `sees` key is OWNER ONLY (fail closed).
        let limits = sheet.part_limits().map_err(unusable)?;
        let policy = sheet
            .policy(
                &kinds,
                &PartKinds::of(&kinds, &limits),
                &owner.id.canonical(),
                groups,
            )
            .map_err(unusable)?
            .lowered_by(Arc::clone(&self.lowering));
        let (parts, unserved) = self
            .natives
            .as_ref()
            .map_or_else(crate::NativeParts::none, |source| source.parts(&kinds))
            .completed(&sheet, &kinds, self.natives.is_some())
            .map_err(unusable)?;
        crate::native_source::say_unserved(self.module, &unserved);
        let declared = parts.declaration(&kinds, policy.ceilings())?;
        let projections = sheet.projections(&kinds).map_err(unusable)?;
        let history = sheet.history_kinds(&kinds).map_err(unusable)?;
        let forms = sheet.form_entries().map_err(unusable)?;
        let host = ObjectHost::start_policed(
            self.module,
            store,
            owner.clone(),
            rights,
            declared,
            kinds,
            &shipped_words(),
            parts
                .into_natives(sheet.declared_params())
                .with_projections(projections)
                .with_history(history),
            &limits,
            policy,
        )
        .map_err(unusable)?;
        Ok(host.with_forms(forms))
    }
}

#[allow(clippy::needless_pass_by_value)] // used as a `map_err` function: it takes the error by value
fn unusable(problem: StartProblem) -> io::Error {
    io::Error::other(format!("{problem:?}"))
}

impl ModuleService for HostService {
    fn module(&self) -> ModuleName {
        ModuleName::new(self.module)
    }

    fn identity(&self) -> ServerIdentity {
        ServerIdentity::new(self.module, env!("CARGO_PKG_VERSION"))
    }

    fn about(&self) -> About {
        About(
            "Serves the kinds a module ships as a sheet (catalog/commands.json), with no code of the module's own.",
        )
    }
}

impl ServiceStart for HostService {
    type Parts = ObjectHost;

    fn sample(&self) -> io::Result<(ObjectHost, PersonRef)> {
        // The shell asks for the sample from inside its runtime: a nested runtime would panic, so the future is run by a plain executor
        // (the in-memory store needs no reactor).
        let me = PersonRef {
            id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new()))
                .map_err(io::Error::other)?,
            art: PersonArt::Person,
            abzug: None,
        };
        // The store is OWNED by `me` from its first open (no write is accepted by a store without an owner); no record is born.
        let options = OpenOptions::default()
            .with_sensitive_unencrypted()
            .with_owner(me.clone());
        let store = futures_executor::block_on(TursoStore::open_with(":memory:", options))
            .map_err(io::Error::other)?;
        let parts = self.parts(Arc::new(store), &me)?;
        // The sample step: the records the package ships, read-only, in THIS in-memory store only. `open` never comes here.
        if let Some(set) = self.sample_set().map_err(unusable)? {
            parts
                .seed(self.module, &self.modules_dir.join(self.module), &set)
                .map_err(unusable)?;
        }
        Ok((parts, me))
    }

    async fn open(&self, data: &PrivateDataDir, me: &PersonRef) -> io::Result<ObjectHost> {
        // The store is OWNED by the stamped installation owner `me` from its first open (idempotent: a later open must bring the same
        // person, another one is refused by the store); `me` is never taken from anywhere else, and no record is born for it.
        let options = OpenOptions::default().with_owner(me.clone());
        let store = TursoStore::open_with(data.path().join("objects.db"), options)
            .await
            .map_err(io::Error::other)?;
        self.parts(Arc::new(store), me)
    }
}
