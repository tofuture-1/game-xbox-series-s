//! The pipelines whose work was recorded last: when the card goes away, the
//! report names them, so a hang can be traced to the pass that caused it
//! (the system's own breadcrumbs need DRED, which the missing D3D12 debug
//! layer keeps off here).
//!
//! Cheap on purpose: one short string per dispatch, kept in a ring.

use std::collections::VecDeque;
use std::sync::Mutex;

/// How many of them are kept.
const KEEP: usize = 64;

static LAST: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Notes a dispatch's pipeline (its name, and the group size).
pub(crate) fn note(name: &str, group: [u32; 3]) {
    let line = format!("{name} {}x{}x{}", group[0], group[1], group[2]);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.len() == KEEP {
        last.pop_front();
    }
    last.push_back(line);
}

/// The pipelines noted last, oldest first.
pub(crate) fn dump() -> Vec<String> {
    LAST.lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .cloned()
        .collect()
}
