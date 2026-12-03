use super::locator_description::LocatorDescription;
use super::{
    action_settle::net_changes, legacy_engine::LegacyEngine, locate, model_walk,
    read_window_refresh,
};
use crate::locator::live_locator::DeferredRowScan;
use crate::wait::deadline::{now, sleep};
use crate::{
    AppId, AppModel, ChangeSet, Deadline, EngineError, PlatformAdapter, RefusalCode, Target,
    WaitCondition, WaitOutcome,
};
use std::time::Duration;

const FINAL_READ_RESERVE: Duration = Duration::from_millis(1_500);

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn wait_for(
        &self,
        app: &AppId,
        condition: &WaitCondition,
        deadline: Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        let started = now();
        let condition_deadline = condition_deadline(deadline);
        if let WaitCondition::Gone {
            target: Target::Id { id },
        }
        | WaitCondition::State {
            target: Target::Id { id },
            ..
        }
        | WaitCondition::Focus {
            target: Target::Id { id },
        } = condition
            && !condition_deadline.is_expired()
        {
            let gone_at = self.with_state(app, condition_deadline, |_, state, _| {
                if state.table.knows(*id) {
                    return Ok(None);
                }
                if matches!(condition, WaitCondition::Gone { .. }) && state.table.issued(*id) {
                    return Ok(Some(
                        state.history.latest().map_or(0, |model| model.version),
                    ));
                }
                Err(locate::stale())
            })?;
            if let Some(version) = gone_at {
                return Ok(outcome(true, version, started, unchanged(version), None));
            }
        }
        let mut version = 0;
        let mut baseline = None;
        let mut baseline_captured = false;
        let mut last_committed: Option<AppModel> = None;
        let mut last_poll_ephemeral = false;
        let mut last_window = None;
        let mut overflow = false;
        let mut met_now = false;
        while !condition_deadline.is_expired() {
            let poll = self.with_state(app, condition_deadline, |live, state, file| {
                let previous = state.history.latest().cloned();
                if !baseline_captured {
                    baseline = previous.clone();
                    baseline_captured = true;
                }
                version = previous.as_ref().map_or(version, |model| model.version);
                let window = match condition {
                    WaitCondition::Gone {
                        target: Target::Id { id },
                    }
                    | WaitCondition::State {
                        target: Target::Id { id },
                        ..
                    }
                    | WaitCondition::Focus {
                        target: Target::Id { id },
                    } => state.window_for_node(*id),
                    WaitCondition::Gone { target }
                    | WaitCondition::State { target, .. }
                    | WaitCondition::Focus { target } => previous
                        .as_ref()
                        .and_then(|model| locate::window_hint(model, &state.descriptions, target)),
                    _ => None,
                };
                let scan = match condition {
                    WaitCondition::Gone { target } => DeferredRowScan::for_target(target),
                    _ => None,
                };
                let read = if matches!(condition, WaitCondition::Text { .. }) {
                    read_window_refresh::refresh_on_screen(
                        &self.adapter,
                        live,
                        state,
                        condition_deadline,
                    )?
                } else {
                    read_window_refresh::refresh_or_default_scanned(
                        &self.adapter,
                        live,
                        state,
                        window,
                        condition_deadline,
                        scan,
                    )?
                };
                state.save(file)?;
                if read.committed {
                    version = read.model.version;
                    last_committed = Some(read.model.clone());
                }
                last_poll_ephemeral = !read.committed;
                last_window = window;
                overflow |=
                    state.observation_busy || super::degraded_inventory::cg_truncated(&read.model);
                met(
                    &read.model,
                    &state.descriptions,
                    condition,
                    read.locator_scan_complete,
                )
            });
            match poll {
                Ok(true) => {
                    met_now = true;
                    break;
                }
                Ok(false) => {}
                Err(error) if error.code == RefusalCode::Timeout => {
                    if condition_deadline.is_expired() {
                        break;
                    }
                }
                Err(error) => return Err(error),
            }
            sleep(
                condition_deadline
                    .remaining()
                    .min(Duration::from_millis(100)),
            );
        }
        let (version, changes, final_model) =
            self.with_state(app, deadline, |live, state, file| {
                let mut after = if last_poll_ephemeral {
                    None
                } else {
                    last_committed.clone()
                };
                if last_poll_ephemeral {
                    let final_deadline =
                        deadline.capped(FINAL_READ_RESERVE.min(deadline.remaining()));
                    if let Ok(read) = read_window_refresh::refresh_or_default_scanned(
                        &self.adapter,
                        live,
                        state,
                        last_window,
                        final_deadline,
                        None,
                    ) {
                        if read.committed {
                            after = Some(read.model);
                        }
                    }
                    let _ = state.save(file);
                }
                let before = baseline.clone();
                let (version, mut changes) = match (before, after.clone()) {
                    (Some(before), Some(after)) => {
                        let mut changes = net_changes(state, &before, &after);
                        changes.overflow |= before.truncated.is_some() || after.truncated.is_some();
                        (after.version, changes)
                    }
                    (None, Some(after)) => (
                        after.version,
                        ChangeSet {
                            from: after.version,
                            to: after.version,
                            records: Vec::new(),
                            churn: Vec::new(),
                            overflow: true,
                        },
                    ),
                    (before, None) => {
                        let version = before.map_or(0, |model| model.version);
                        (
                            version,
                            ChangeSet {
                                from: version,
                                to: version,
                                records: Vec::new(),
                                churn: Vec::new(),
                                overflow: true,
                            },
                        )
                    }
                };
                changes.overflow |= overflow;
                Ok((version, changes, after))
            })?;
        Ok(outcome(met_now, version, started, changes, final_model))
    }
}

fn condition_deadline(deadline: Deadline) -> Deadline {
    let remaining = deadline.remaining();
    let reserve = FINAL_READ_RESERVE.min(remaining / 4);
    deadline.capped(remaining.saturating_sub(reserve))
}

fn met(
    model: &AppModel,
    descriptions: &std::collections::BTreeMap<crate::NodeId, LocatorDescription>,
    condition: &WaitCondition,
    scan_complete: bool,
) -> Result<bool, EngineError> {
    Ok(match condition {
        WaitCondition::Text { text } => {
            let folded = text.to_lowercase();
            let mut found = false;
            model_walk::visit(model, |_, _, node| {
                found |= match node {
                    model_walk::ModelNode::Text(item) => {
                        locate::matches_text(&item.text, None, &folded)
                    }
                    model_walk::ModelNode::Control(control) => {
                        locate::matches_text(&control.name, control.value.as_deref(), &folded)
                            || descriptions.get(&control.id).is_some_and(|description| {
                                locate::matches_text(&description.text, None, &folded)
                            })
                    }
                    model_walk::ModelNode::Block(_) => false,
                };
            });
            found
        }
        WaitCondition::Gone { target } => {
            evidence_complete(model, scan_complete)
                && resolve(model, descriptions, target, scan_complete)?.is_none()
        }
        WaitCondition::Window { title, kind } => model.windows.iter().any(|window| {
            title
                .as_ref()
                .is_none_or(|title| window.title.to_lowercase().contains(&title.to_lowercase()))
                && kind.is_none_or(|kind| window.kind == kind)
        }),
        WaitCondition::Focus { target } => {
            let id = resolve(model, descriptions, target, scan_complete)?;
            exact_or_complete(model, target) && id.is_some_and(|id| model.focused == Some(id))
        }
        WaitCondition::State { target, state } => {
            let id = resolve(model, descriptions, target, scan_complete)?;
            exact_or_complete(model, target)
                && id
                    .and_then(|id| model_walk::control(model, id))
                    .is_some_and(|control| control.state.states.contains(state))
        }
    })
}

fn evidence_complete(model: &AppModel, scan_complete: bool) -> bool {
    model.truncated.is_none() || (scan_complete && !super::degraded_inventory::cg_truncated(model))
}

fn exact_or_complete(model: &AppModel, target: &Target) -> bool {
    model.truncated.is_none() || matches!(target, Target::Id { .. })
}

fn resolve(
    model: &AppModel,
    descriptions: &std::collections::BTreeMap<crate::NodeId, LocatorDescription>,
    target: &Target,
    scan_complete: bool,
) -> Result<Option<crate::NodeId>, EngineError> {
    match locate::resolve(model, descriptions, target) {
        Ok(id) => Ok(Some(id)),
        Err(error)
            if matches!(
                error.code,
                RefusalCode::StaleRef | RefusalCode::LocateNotFound
            ) || (!evidence_complete(model, scan_complete)
                && matches!(
                    error.code,
                    RefusalCode::LocateScopeNotFound | RefusalCode::LocateNthOutOfRange
                )) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn outcome(
    met: bool,
    version: u64,
    started: std::time::Instant,
    changes: ChangeSet,
    model: Option<AppModel>,
) -> WaitOutcome {
    let elapsed_ms =
        u64::try_from(now().saturating_duration_since(started).as_millis()).unwrap_or(u64::MAX);
    WaitOutcome {
        met,
        version,
        elapsed_ms,
        changes,
        model,
    }
}

fn unchanged(version: u64) -> ChangeSet {
    ChangeSet {
        from: version,
        to: version,
        records: Vec::new(),
        churn: Vec::new(),
        overflow: false,
    }
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "wait_scan_tests.rs"]
mod scan_tests;

#[cfg(test)]
#[path = "wait_deadline_tests.rs"]
mod deadline_tests;
