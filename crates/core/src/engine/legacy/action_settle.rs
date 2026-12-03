use super::{
    app_state::LegacyAppState,
    degraded_inventory,
    legacy_engine::LegacyEngine,
    live_app::{LiveApp, before_verification},
    model_walk, read_menubar, read_reconcile, read_retry, read_snapshots, read_window,
    window_inventory::{self, WindowInventory},
    window_read::WindowRead,
};
use crate::adapter::accessibility_window::AccessibilityWindow;
use crate::engine::model::{
    diff::diff, item_walk::item_id, model_history::ModelHistory, model_index::ModelIndex,
};
use crate::engine::settle::settle_machine::{HARD_CAP, SettleMachine};
use crate::storage::state_file::StateFile;
use crate::wait::deadline::{now, sleep};
use crate::{
    AppModel, Change, ChangeSet, ChangesSince, Deadline, EngineError, EngineTiming, NodeId,
    PlatformAdapter, RefusalCode, Settle,
};
use std::collections::HashSet;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(100);
const FINAL_READ_RESERVE: Duration = Duration::from_millis(1_500);
const POLL_READ_CAP: Duration = Duration::from_millis(1_500);

pub(super) struct ActionSettle<'a> {
    pub(super) before: &'a AppModel,
    pub(super) window: Option<NodeId>,
    pub(super) target: NodeId,
    pub(super) deadline: Deadline,
    pub(super) verified: bool,
}

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn settle_action(
        &self,
        live: &LiveApp,
        state: &mut LegacyAppState,
        file: &StateFile,
        request: ActionSettle<'_>,
    ) -> (Settle, ChangeSet, Option<AppModel>) {
        let started = now();
        let settle_start_remaining = request.deadline.remaining();
        let reserve = final_read_reserve(request.deadline).min(settle_start_remaining / 2);
        let deadline_bound = settle_start_remaining < HARD_CAP;
        let deadline = settle_deadline(request.deadline, reserve);
        let timing = EngineTiming::start("settle", deadline);
        let mut machine = SettleMachine::new(
            self.quiet,
            deadline.expires_at().saturating_duration_since(started),
        )
        .with_target(request.target)
        .with_deadline_bound(deadline_bound);
        machine.observe(Duration::ZERO, HashSet::new(), request.verified);
        let mut latest = None;
        let mut latest_refreshed_menubar = false;
        let mut loop_failed = false;
        let mut terminal_read_failed = false;
        let mut cg_stalled = false;
        let selection = |final_read, refresh_menubar| WindowRead::AfterAction {
            target: request.window,
            before: request.before,
            final_read,
            refresh_menubar,
        };
        let settle = loop {
            if let Some(settle) = machine.capped(now().saturating_duration_since(started)) {
                break settle;
            }
            let poll = deadline.capped(POLL_READ_CAP.min(deadline.remaining()));
            let refresh_menubar = machine
                .observe(
                    now().saturating_duration_since(started),
                    HashSet::new(),
                    request.verified,
                )
                .is_some();
            match read_window::read(
                &self.adapter,
                live,
                state,
                selection(false, refresh_menubar),
                poll,
            ) {
                Ok((model, focused)) => {
                    cg_stalled |= degraded_inventory::cg_truncated(&model);
                    let previous = latest.as_ref().unwrap_or(request.before);
                    let changed =
                        changed_ids(previous, &model, request.window, focused, request.before);
                    let done = machine.observe(
                        now().saturating_duration_since(started),
                        changed,
                        request.verified,
                    );
                    latest_refreshed_menubar = refresh_menubar;
                    latest = Some(model);
                    if let Some(settle) = done {
                        break settle;
                    }
                }
                Err(error) => {
                    loop_failed = true;
                    terminal_read_failed |= terminal_post_action_failure(&error);
                    cg_stalled |= read_retry::cg_stalled(&error);
                }
            }
            sleep(deadline.remaining().min(POLL_INTERVAL));
        };
        let settle = match settle {
            Settle::Capped { ms } if request.deadline.is_expired() => Settle::Deadline { ms },
            other => other,
        };
        drop(timing);
        let clean = matches!(settle, Settle::Quiet { .. }) && !state.observation_busy;
        let mut final_read_failed = false;
        if !clean || cg_stalled || !latest_refreshed_menubar {
            let final_deadline = request.deadline.capped(reserve);
            let mut full_read = !clean || cg_stalled;
            if !full_read {
                let refreshed = latest.as_ref().map(|committed| {
                    refresh_menubar_model(&self.adapter, live, state, final_deadline, committed)
                });
                match refreshed {
                    Some(Ok(Some(model))) => {
                        latest_refreshed_menubar = true;
                        latest = Some(model);
                    }
                    Some(Ok(None)) | None => full_read = true,
                    Some(Err(error)) => {
                        let terminal = terminal_post_action_failure(&error);
                        final_read_failed = true;
                        terminal_read_failed |= terminal;
                        cg_stalled |= read_retry::cg_stalled(&error);
                        full_read = !terminal;
                    }
                }
            }
            if full_read {
                let remaining = final_deadline.remaining();
                let probe_share = if cg_stalled {
                    remaining / 2
                } else {
                    remaining * 3 / 4
                };
                let final_probe = final_deadline.capped(probe_share);
                match read_window::read(
                    &self.adapter,
                    live,
                    state,
                    selection(true, false),
                    final_probe,
                ) {
                    Ok((model, _)) => {
                        latest_refreshed_menubar = true;
                        latest = Some(model);
                    }
                    Err(error) => {
                        final_read_failed = true;
                        terminal_read_failed |= terminal_post_action_failure(&error);
                        if read_retry::cg_stalled(&error) {
                            let windows =
                                final_accessibility_windows(&self.adapter, live, final_deadline);
                            if let Ok(model) =
                                degraded_inventory::bind_after_action(live, state, windows)
                            {
                                latest = Some(model);
                            }
                        }
                    }
                }
            }
        }
        if let Some(model) = latest
            && state.save(file).is_ok()
        {
            let mut changes = net_changes(state, request.before, &model);
            changes.overflow |= request.before.truncated.is_some()
                || loop_failed
                || final_read_failed
                || cg_stalled
                || state.observation_busy
                || model.truncated.is_some();
            let carry = (!terminal_read_failed && latest_refreshed_menubar).then_some(model);
            return (settle, changes, carry);
        }
        let version = request.before.version;
        (
            settle,
            ChangeSet {
                from: version,
                to: version,
                records: Vec::new(),
                churn: Vec::new(),
                overflow: true,
            },
            None,
        )
    }
}

fn refresh_menubar_model(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    state: &mut LegacyAppState,
    deadline: Deadline,
    committed: &AppModel,
) -> Result<Option<AppModel>, EngineError> {
    let infos =
        window_inventory::list_for_model(adapter, &live.info, before_verification(deadline))?;
    let mut inventory =
        window_inventory::bind(adapter, &mut state.table, &live.info, infos, deadline)?;
    let committed_is_latest = state
        .history
        .latest()
        .is_some_and(|model| model.version == committed.version);
    if !committed_is_latest
        || !same_windows(&inventory, committed)
        || !prepare_carried_windows(&mut inventory, committed)
    {
        return Ok(None);
    }
    let force_renderer_accessibility = state.renderer.request_accessibility(
        adapter,
        live,
        !inventory.summaries.is_empty(),
        deadline,
    );
    let remaining = deadline.remaining();
    let menubar_deadline = deadline.capped(Duration::from_millis(400).min(remaining / 2));
    let menubar = read_menubar::read(
        adapter,
        live,
        menubar_deadline,
        force_renderer_accessibility,
    )?;
    live.verify(adapter, deadline)?;
    let snapshots = read_snapshots::WindowSnapshots {
        captured: Vec::new(),
        inaccessible: Vec::new(),
        truncated: None,
    };
    let mut model =
        read_reconcile::reconcile(state, live.id.clone(), &inventory, snapshots, Some(menubar))?;
    model.truncated = committed.truncated.clone();
    state.history.push(model.clone());
    Ok(Some(model))
}

fn prepare_carried_windows(inventory: &mut WindowInventory, committed: &AppModel) -> bool {
    inventory.summaries.sort_by_key(|summary| {
        committed
            .windows
            .iter()
            .position(|window| window.id == summary.id)
    });
    let Some(focused) = committed.focused else {
        return true;
    };
    let Some(window) = model_walk::window_of(committed, focused) else {
        return false;
    };
    for summary in &mut inventory.summaries {
        summary.focused = summary.id == window;
    }
    true
}

fn same_windows(inventory: &WindowInventory, model: &AppModel) -> bool {
    inventory.summaries.len() == model.windows.len()
        && inventory.summaries.iter().all(|summary| {
            model
                .windows
                .iter()
                .any(|window| window.id == summary.id && window.kind == summary.kind)
        })
}
fn terminal_post_action_failure(error: &EngineError) -> bool {
    matches!(
        error.code,
        RefusalCode::AppNotFound | RefusalCode::WindowNotFound
    )
}

fn final_accessibility_windows(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    deadline: Deadline,
) -> Vec<AccessibilityWindow> {
    adapter
        .list_accessibility_windows(&app.info, before_verification(deadline))
        .ok()
        .filter(|windows| {
            window_inventory::valid_accessibility_windows(windows, &app.info)
                && app.verify(adapter, deadline).is_ok()
        })
        .unwrap_or_default()
}
fn final_read_reserve(deadline: Deadline) -> Duration {
    FINAL_READ_RESERVE.min(deadline.remaining().saturating_add(deadline.elapsed()) / 4)
}
fn settle_deadline(deadline: Deadline, reserve: Duration) -> Deadline {
    let remaining = deadline.remaining();
    deadline.capped(HARD_CAP.min(remaining.saturating_sub(reserve)))
}
#[cfg(test)]
#[path = "action_settle_final_tests.rs"]
mod final_tests;
#[cfg(test)]
#[path = "action_settle_refresh_tests.rs"]
mod refresh_tests;
#[cfg(test)]
#[path = "action_settle_tests.rs"]
mod tests;
/// The net change from `before` to `after`, from history when it still holds `before`, else from the two models.
pub(super) fn net_changes(
    state: &LegacyAppState,
    before: &AppModel,
    after: &AppModel,
) -> ChangeSet {
    if let ChangesSince::Changes(changes) = state.history.changes_since(before.version) {
        return changes;
    }
    let mut history = ModelHistory::new();
    history.push(before.clone());
    history.push(after.clone());
    match history.changes_since(before.version) {
        ChangesSince::Changes(changes) => changes,
        ChangesSince::Gone => ChangeSet {
            from: before.version,
            to: after.version,
            records: Vec::new(),
            churn: Vec::new(),
            overflow: true,
        },
    }
}
fn changed_ids(
    before: &AppModel,
    after: &AppModel,
    target: Option<NodeId>,
    focused: Option<NodeId>,
    baseline: &AppModel,
) -> HashSet<NodeId> {
    let watched: HashSet<_> = after
        .windows
        .iter()
        .chain(&before.windows)
        .filter(|window| !baseline.windows.iter().any(|old| old.id == window.id))
        .map(|window| window.id)
        .chain(target)
        .chain(focused)
        .collect();
    let relevant = |index: &ModelIndex<'_>, id: NodeId| {
        target.is_none()
            || watched.contains(&id)
            || index
                .slots
                .get(&id)
                .is_some_and(|slot| watched.contains(&slot.container))
    };
    let mut ids = HashSet::new();
    let previous = ModelIndex::build(before);
    let current = ModelIndex::build(after);
    for change in diff(before, after) {
        let id = match &change {
            Change::Added { item, .. } => item_id(item),
            Change::Removed { id, .. }
            | Change::Replaced { id, .. }
            | Change::BlockMeta { id, .. }
            | Change::WindowMeta { id, .. }
            | Change::Text { id, .. }
            | Change::Value { id, .. }
            | Change::States { id, .. }
            | Change::Moved { id, .. }
            | Change::WindowClosed { id } => *id,
            Change::Title { window, .. } => *window,
            Change::WindowOpened { window } => {
                ids.insert(window.id);
                continue;
            }
            Change::Focus { from, to } => {
                ids.extend(from.iter().copied().filter(|id| relevant(&previous, *id)));
                ids.extend(to.iter().copied().filter(|id| relevant(&current, *id)));
                continue;
            }
            Change::MenuOpened { menu } => menu.id,
            Change::MenuClosed { id } => *id,
            Change::Truncated { .. } => {
                ids.extend(target.or_else(|| after.windows.first().map(|window| window.id)));
                continue;
            }
        };
        if relevant(&previous, id) || relevant(&current, id) {
            ids.insert(id);
        }
    }
    ids
}
