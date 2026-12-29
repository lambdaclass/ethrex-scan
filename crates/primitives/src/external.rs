//! Process-wide switch for requests to third parties (Sourcify, OpenChain, price
//! feeds, web fonts). With it off, the explorer only talks to its own node.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Sets whether third-party services may be contacted. Call it once, at startup.
pub fn set_external_lookups(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn external_lookups_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}
