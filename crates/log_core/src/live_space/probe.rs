//! Counts of the builds of Live Log Spaces, for the app's perf probes (its
//! `diagnostics::probe` reads them). Counted in `testing` builds only; in any
//! other a build costs nothing here.

#[cfg(any(test, feature = "testing"))]
pub use counted::{Builds, take_builds};
#[cfg(any(test, feature = "testing"))]
pub(super) use counted::{build_done, build_started};

#[cfg(any(test, feature = "testing"))]
mod counted {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    use std::time::Instant;

    /// `Plan::build` calls that added to the last build, those that built from
    /// scratch, and the ns inside each kind.
    #[derive(Default, Clone, Copy, Debug, PartialEq)]
    pub struct Builds {
        pub added: usize,
        pub added_ns: usize,
        pub scratch: usize,
        pub scratch_ns: usize,
    }

    static BUILDS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

    pub(in crate::live_space) fn build_started() -> Instant {
        Instant::now()
    }

    pub(in crate::live_space) fn build_done(added: bool, since: Instant) {
        let at = if added { 0 } else { 2 };
        BUILDS[at].fetch_add(1, Relaxed);
        BUILDS[at + 1].fetch_add(since.elapsed().as_nanos() as usize, Relaxed);
    }

    /// What was counted since the last call; they start again.
    pub fn take_builds() -> Builds {
        Builds {
            added: BUILDS[0].swap(0, Relaxed),
            added_ns: BUILDS[1].swap(0, Relaxed),
            scratch: BUILDS[2].swap(0, Relaxed),
            scratch_ns: BUILDS[3].swap(0, Relaxed),
        }
    }
}

#[cfg(not(any(test, feature = "testing")))]
#[inline(always)]
pub(super) fn build_started() {}
#[cfg(not(any(test, feature = "testing")))]
#[inline(always)]
pub(super) fn build_done(_: bool, _: ()) {}
