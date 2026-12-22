//! Whether the host may serve a sheet: its `host` line, and the module name it asks to serve (joint cut, CUT-installer-catalog §10).
//!
//! Pattern: Chain of Responsibility (the checks run in order; the first that says no is the start problem, with its reason word) over the
//! port [`Grants`] (what the signed catalog says about names; the catalog words are C3's, so the port has a fake until they exist).
//! Deviation: none.
//!
//! What the sheet states: `module` (the name it serves), `host` (`">= 0.2"`: the oldest host it works with). What the starter hands
//! over: the name it asks the host to serve and the package whose file the sheet is. The host never decides a name by itself.

use crate::StartProblem;
use crate::limits::reason;
use crate::start::problem;

/// Pattern: Value Object - a version of the host, up to three numbers (`0.2` is `0.2.0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HostVersion(u64, u64, u64);

impl HostVersion {
    /// The version of `text` (`1`, `0.2` or `0.2.1`); `None`: it is none of these.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().split('.');
        let mut next = || -> Option<u64> { parts.next().map_or(Some(0), |p| p.parse().ok()) };
        let version = Self(next()?, next()?, next()?);
        parts.next().is_none().then_some(version)
    }
}

/// The oldest host a sheet works with, from its `host` line (`">= 0.2"`).
///
/// # Errors
/// [`StartProblem`] `host.sheet.host-line`: the line is not `>= x[.y[.z]]`.
pub fn host_need(kind: &str, line: &str) -> Result<HostVersion, StartProblem> {
    line.trim()
        .strip_prefix(">=")
        .and_then(HostVersion::parse)
        .ok_or_else(|| problem(reason::HOST_LINE, kind, line))
}

/// Pattern: Port - what the signed catalog says about module names. The catalog supplies it (a fake until its words exist).
pub trait Grants {
    /// The name is reserved (vault, account, person, every native module): the list is catalog data, not code.
    fn reserved(&self, name: &str) -> bool;
    /// The packages that claim the name.
    fn claimants(&self, name: &str) -> Vec<String>;
    /// The package the name is granted to; `None`: granted to none.
    fn granted_to(&self, name: &str) -> Option<String>;
}

/// What the starter hands over about the sheet it starts the host for.
#[derive(Clone, Copy, Debug)]
pub struct SheetClaim<'a> {
    /// The `module` the sheet states.
    pub module: &'a str,
    /// The `host` line the sheet states; empty: none (any host).
    pub host_line: &'a str,
    /// The module name the starter asks the host to serve (`--module`).
    pub asked: &'a str,
    /// The package the sheet file belongs to.
    pub package: &'a str,
}

/// Whether `host` may serve the sheet of `claim`.
///
/// # Errors
/// [`StartProblem`], in this order: `host-line`, `host-too-old`, `name-mismatch` (the sheet's `module` is not the name asked),
/// `reserved-name`, `duplicate-claim`, `name-mismatch` again when the name is granted to no one, `not-the-owner` (the sheet's package
/// is not the one granted the name).
pub fn admit(
    claim: &SheetClaim<'_>,
    host: HostVersion,
    grants: &dyn Grants,
) -> Result<(), StartProblem> {
    let name = claim.module;
    if !claim.host_line.trim().is_empty() && host_need(name, claim.host_line)? > host {
        return Err(problem(reason::HOST_TOO_OLD, name, claim.host_line));
    }
    if name != claim.asked {
        return Err(problem(reason::NAME_MISMATCH, name, claim.asked));
    }
    if grants.reserved(name) {
        return Err(problem(reason::RESERVED_NAME, name, name));
    }
    if grants.claimants(name).len() > 1 {
        return Err(problem(reason::DUPLICATE_CLAIM, name, name));
    }
    match grants.granted_to(name) {
        None => Err(problem(reason::NAME_MISMATCH, name, "no grant")),
        Some(owner) if owner != claim.package => {
            Err(problem(reason::NOT_THE_OWNER, name, claim.package))
        }
        Some(_) => Ok(()),
    }
}

/// Pattern: Fake - fixed grants (kit rows, and a host started by hand with no catalog).
#[derive(Clone, Debug, Default)]
pub struct StaticGrants {
    reserved: Vec<String>,
    claims: Vec<(String, String)>,
    granted: Vec<(String, String)>,
}

impl StaticGrants {
    /// No grant at all.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// The name is reserved.
    #[must_use]
    pub fn reserving(mut self, name: &str) -> Self {
        self.reserved.push(name.into());
        self
    }

    /// The package claims the name (a claim, not a grant).
    #[must_use]
    pub fn claimed(mut self, name: &str, package: &str) -> Self {
        self.claims.push((name.into(), package.into()));
        self
    }

    /// The name is granted to the package (which also claims it).
    #[must_use]
    pub fn granting(mut self, name: &str, package: &str) -> Self {
        self.granted.push((name.into(), package.into()));
        self.claimed(name, package)
    }
}

impl Grants for StaticGrants {
    fn reserved(&self, name: &str) -> bool {
        self.reserved.iter().any(|r| r == name)
    }
    fn claimants(&self, name: &str) -> Vec<String> {
        self.claims
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, p)| p.clone())
            .collect()
    }
    fn granted_to(&self, name: &str) -> Option<String> {
        self.granted
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, p)| p.clone())
    }
}
