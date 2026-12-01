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
    quiet_since: Option<Duration>,
    previous: HashSet<NodeId>,
    ignored: HashSet<NodeId>,
    verified: bool,
}

impl SettleMachine {
    pub(crate) fn new(quiet: Duration, time_left: Duration) -> Self {
        Self {
            quiet,
            cap: time_left.min(HARD_CAP),
            quiet_since: None,
            previous: HashSet::new(),
            ignored: HashSet::new(),
            verified: false,
        }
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
        self.ignored.extend(self.previous.intersection(&changed));
        if changed.iter().any(|id| !self.ignored.contains(id)) {
            self.quiet_since = Some(elapsed);
        }
        self.previous = changed;
        if verified && !self.verified {
            self.quiet_since.get_or_insert(elapsed);
            self.verified = true;
        }
        let quiet = if self.verified {
            VERIFIED_QUIET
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

    pub(crate) fn capped(&self, elapsed: Duration) -> Option<Settle> {
        (elapsed >= self.cap).then(|| Settle::Capped {
            ms: millis(elapsed),
        })
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "settle_machine_tests.rs"]
mod tests;
