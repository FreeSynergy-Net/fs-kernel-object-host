//! The bounds of one `sees` decision, as data with a floor.
//!
//! Pattern: Value Object (numbers the sheet may LOWER or set inside the floor; the code floor is the hard maximum) - hops bound the
//! chain `through` may follow, the scan ceiling bounds how many records one question reads (S3, S7). Deviation: none.

/// The hops `through` may follow when the sheet says nothing.
pub const SEES_HOPS_DEFAULT: usize = 4;
/// The most hops any sheet gets (the floor of the code; a bigger number is refused).
pub const SEES_HOPS_HARD_MAX: usize = 8;
/// The records one question may read (a list scan, a join lookup) when the sheet says nothing.
pub const SEES_SCAN_DEFAULT: usize = 5_000;
/// The most records any sheet allows one question to read.
pub const SEES_SCAN_HARD_MAX: usize = 50_000;

/// Pattern: Value Object - the bounds in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeesLimits {
    hops: usize,
    scan: usize,
}

impl Default for SeesLimits {
    fn default() -> Self {
        Self {
            hops: SEES_HOPS_DEFAULT,
            scan: SEES_SCAN_DEFAULT,
        }
    }
}

impl SeesLimits {
    /// The bounds `hops` and `scan`. Zero or above the floor is REFUSED, never clamped (a sheet can lower them, never lift the floor).
    ///
    /// # Errors
    /// [`SeesLimitOverCeiling`] with the sheet key (`hops` or `scan`) that is zero or above the floor.
    pub fn new(hops: usize, scan: usize) -> Result<Self, SeesLimitOverCeiling> {
        if !(1..=SEES_HOPS_HARD_MAX).contains(&hops) {
            return Err(SeesLimitOverCeiling("hops"));
        }
        if !(1..=SEES_SCAN_HARD_MAX).contains(&scan) {
            return Err(SeesLimitOverCeiling("scan"));
        }
        Ok(Self { hops, scan })
    }

    /// The hops allowed.
    #[must_use]
    pub fn hops(self) -> usize {
        self.hops
    }

    /// The records one question may read.
    #[must_use]
    pub fn scan(self) -> usize {
        self.scan
    }
}

/// A `sees_limits` key of the sheet (the name it carries) that is zero or above the floor of the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeesLimitOverCeiling(pub &'static str);
