//! Polling policy for the post-action model. Without a verified postcondition, a silent
//! model gets a three-second window to show its first change before it can count as quiet.

use crate::{NodeId, Settle};
use std::collections::HashSet;
use std::time::Duration;

const VERIFIED_QUIET: Duration = Duration::from_millis(150);
const FIRST_CHANGE_WINDOW: Duration = Duration::from_secs(3);
pub(crate) const HARD_CAP: Duration = Duration::from_secs(5);
pub(crate) const DEFAULT_QUIET: Duration = Duration::from_millis(500);

pub(crate) struct SettleMachine {
    quiet: Duration,
    cap: Duration,
    deadline_bound: bool,
    quiet_since: Option<Duration>,
    seen_changes: HashSet<NodeId>,
    verified: bool,
    target: Option<NodeId>,
}

impl SettleMachine {
    pub(crate) fn new(quiet: Duration, time_left: Duration) -> Self {
        Self {
            quiet,
            cap: time_left.min(HARD_CAP),
            deadline_bound: time_left < HARD_CAP,
            quiet_since: None,
            seen_changes: HashSet::new(),
            verified: false,
            target: None,
        }
    }

    /// Names the action's own element: its changes always restart the quiet window, because a field that echoes
    /// its first character and is reformatted or autocompleted later must not settle on the echo.
    pub(crate) fn with_target(mut self, target: NodeId) -> Self {
        self.target = Some(target);
        self
    }

    pub(crate) fn with_deadline_bound(mut self, deadline_bound: bool) -> Self {
        self.deadline_bound = deadline_bound;
        self
    }

    pub(crate) fn observe(
        &mut self,
        elapsed: Duration,
        changed: HashSet<NodeId>,
        verified: bool,
    ) -> Option<Settle> {
        if let Some(capped) = self.capped(elapsed) {
            return Some(capped);
        }
        for id in changed {
            if self.seen_changes.insert(id) || self.target == Some(id) {
                self.quiet_since = Some(elapsed);
            }
        }
        if verified && !self.verified {
            self.quiet_since.get_or_insert(elapsed);
            self.verified = true;
        }
        let quiet = if self.verified {
            self.quiet.min(VERIFIED_QUIET)
        } else {
            self.quiet
        };
        let still = match self.quiet_since {
            Some(since) => elapsed.saturating_sub(since) >= quiet,
            None => elapsed >= self.quiet.max(FIRST_CHANGE_WINDOW),
        };
        still.then(|| Settle::Quiet {
            ms: millis(elapsed),
        })
    }

    /// The settle once its time is up: `Deadline` when the caller's deadline set the limit, `Capped` when the
    /// engine's own cap did.
    pub(crate) fn capped(&self, elapsed: Duration) -> Option<Settle> {
        (elapsed >= self.cap).then(|| {
            let ms = millis(elapsed);
            if self.deadline_bound {
                Settle::Deadline { ms }
            } else {
                Settle::Capped { ms }
            }
        })
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "settle_machine_tests.rs"]
mod tests;
