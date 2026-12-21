//! The host as a module service: the shell of every module service starts it for the module named by `--module`.
//!
//! Pattern: Template Method hooks (`ModuleService`, `ServiceStart` of the shell) - the shell owns words, owner, socket, signals and
//! exit code; this adapter says only WHICH module (a name given at start) and how its parts are made: the sheet the module ships, the
//! rights rule the sheet names, the store in the module's data folder. A sheet that cannot be read, or names no rights rule, is no start
//! (fail closed). Deviation: the module name is taken once at start and lives as long as the process (`ModuleName` holds a `'static` str).

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use fs_kernel_rights::RightsCatalog;
use fs_kernel_service_shell::{About, DataDir, ModuleName, ModuleService, ServiceStart};
use fs_objects::{ObjectId, Store, TursoStore};
use fs_rpc::ServerIdentity;
use fs_types::{BasicValue as _, PersonArt, PersonRef, Reference};

use crate::{
    HostRights, JsonSheet, ObjectHost, SheetSource, StartProblem, declaration_of, shipped_words,
};

/// Where the installed modules keep their sheets (`<module>/catalog/commands.json`).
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
    module: &'static str,
    modules_dir: PathBuf,
}

impl HostService {
    /// The service for module `name`, whose folder is under `modules_dir`. The name is kept for the life of the process.
    ///
    /// # Errors
    /// The name is no module name (1 to 40 bytes of `a-z`, `0-9`, `-`, as the shell's `ModuleName` allows): it never reaches a path.
    pub fn new(name: &str, modules_dir: PathBuf) -> io::Result<Self> {
        if !is_module_name(name) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the module name is 1 to 40 bytes of a-z, 0-9 and hyphens",
            ));
        }
        Ok(Self {
            module: Box::leak(name.to_owned().into_boxed_str()),
            modules_dir,
        })
    }

    fn catalog_text(&self, file: &str) -> io::Result<String> {
        std::fs::read_to_string(
            self.modules_dir
                .join(self.module)
                .join("catalog")
                .join(file),
        )
    }

    fn sheet(&self) -> io::Result<JsonSheet> {
        Ok(JsonSheet::new(
            self.module,
            &self.catalog_text("commands.json")?,
            &self.catalog_text("forms.json").unwrap_or_default(),
        ))
    }

    fn parts(&self, store: Arc<dyn Store>, owner: &PersonRef) -> io::Result<ObjectHost> {
        let sheet = self.sheet()?;
        let kinds = sheet.kinds().map_err(unusable)?;
        let rights_name = sheet
            .rights_name()
            .map_err(unusable)?
            .ok_or_else(|| io::Error::other("the sheet names no rights rule"))?;
        let rights =
            HostRights::named(&rights_name, &RightsCatalog::standard(), owner).map_err(unusable)?;
        let declared =
            declaration_of(&kinds).map_err(|refusal| io::Error::other(format!("{refusal:?}")))?;
        ObjectHost::start(
            self.module,
            store,
            owner.clone(),
            rights,
            declared,
            kinds,
            &shipped_words(),
        )
        .map_err(unusable)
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
        let store =
            futures_executor::block_on(TursoStore::open_in_memory()).map_err(io::Error::other)?;
        let me = PersonRef {
            id: Reference::parse(&format!("urn:uuid:{}", ObjectId::new()))
                .map_err(io::Error::other)?,
            art: PersonArt::Person,
            abzug: None,
        };
        Ok((self.parts(Arc::new(store), &me)?, me))
    }

    async fn open(&self, data: &DataDir, me: &PersonRef) -> io::Result<ObjectHost> {
        let store = TursoStore::open(data.path().join("objects.db"))
            .await
            .map_err(io::Error::other)?;
        self.parts(Arc::new(store), me)
    }
}
