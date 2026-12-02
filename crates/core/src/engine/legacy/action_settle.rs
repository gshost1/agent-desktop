use super::{
    app_state::LegacyAppState,
    degraded_inventory,
    legacy_engine::LegacyEngine,
    live_app::{LiveApp, before_verification},
    read_retry, read_window, window_inventory,
    window_poll::WindowPoll,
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
    AppModel, Block, BlockKind, Change, ChangeSet, ChangesSince, Deadline, EngineTiming, Item,
    NodeId, PlatformAdapter, Settle,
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
        let mut latest_committed = None;
        let mut last_probe = None;
        let mut probe_table = state.table.clone();
        let mut last_poll_had_unread_rows = false;
        let mut loop_failed = false;
        let mut cg_stalled = false;
        let leave_rows_unread = !target_in_row_container(request.before, request.target);
        let selection = |final_read| WindowRead::AfterAction {
            target: request.window,
            before: request.before,
            final_read,
            leave_rows_unread: leave_rows_unread && !final_read,
        };
        let settle = loop {
            if let Some(settle) = machine.capped(now().saturating_duration_since(started)) {
                break settle;
            }
            let poll = deadline.capped(POLL_READ_CAP.min(deadline.remaining()));
            match read_window::read_poll(
                &self.adapter,
                live,
                state,
                WindowPoll::new(selection(false), poll, &mut probe_table),
            ) {
                Ok((model, focused, rows_unread)) => {
                    cg_stalled |= degraded_inventory::cg_truncated(&model);
                    let changed = if rows_unread {
                        if let Some(probe) = last_probe.as_ref() {
                            changed_ids(probe, &model, request.window, focused, request.before)
                        } else {
                            let unread = unread_row_containers(&model);
                            let before = strip_unread_rows(request.before, &unread);
                            let current = strip_unread_rows(&model, &unread);
                            changed_ids(&before, &current, request.window, focused, request.before)
                        }
                    } else {
                        let previous = latest_committed.as_ref().unwrap_or(request.before);
                        changed_ids(previous, &model, request.window, focused, request.before)
                    };
                    let done = machine.observe(
                        now().saturating_duration_since(started),
                        changed,
                        request.verified,
                    );
                    if rows_unread {
                        last_probe = Some(model);
                    } else {
                        latest_committed = Some(model);
                        super::action_settle_probe::resync_probe_table(
                            &state.table,
                            &mut probe_table,
                        );
                    }
                    last_poll_had_unread_rows = rows_unread;
                    if let Some(settle) = done {
                        break settle;
                    }
                }
                Err(error) => {
                    loop_failed = true;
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
        if !clean || cg_stalled || last_poll_had_unread_rows {
            let remaining = request.deadline.remaining();
            let probe_share = if cg_stalled {
                remaining / 2
            } else {
                remaining * 3 / 4
            };
            let final_probe = request.deadline.capped(probe_share);
            let mut final_probe_table = state.table.clone();
            match read_window::read_poll(
                &self.adapter,
                live,
                state,
                WindowPoll::new(selection(true), final_probe, &mut final_probe_table),
            ) {
                Ok((model, _, rows_unread)) => {
                    if rows_unread {
                        final_read_failed = true;
                    } else {
                        latest_committed = Some(model);
                    }
                }
                Err(error) => {
                    final_read_failed = true;
                    if read_retry::cg_stalled(&error) {
                        let windows =
                            final_accessibility_windows(&self.adapter, live, request.deadline);
                        if let Ok(model) =
                            degraded_inventory::bind_after_action(live, state, windows)
                        {
                            latest_committed = Some(model);
                        }
                    }
                }
            }
        }
        if let Some(model) = latest_committed
            && state.save(file).is_ok()
        {
            let mut changes = net_changes(state, request.before, &model);
            changes.overflow |= loop_failed
                || final_read_failed
                || cg_stalled
                || state.observation_busy
                || model.truncated.is_some();
            return (settle, changes, Some(model));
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

fn unread_row_containers(model: &AppModel) -> HashSet<NodeId> {
    let mut ids = HashSet::new();
    for window in &model.windows {
        collect_unread_rows(&window.body, &mut ids);
    }
    if let Some(menubar) = &model.menubar {
        collect_unread_rows(menubar, &mut ids);
    }
    ids
}

fn collect_unread_rows(block: &Block, ids: &mut HashSet<NodeId>) {
    if row_container_block(block) && block.items.is_empty() && block.rows_below.is_some() {
        ids.insert(block.id);
    }
    for item in &block.items {
        if let Item::Block(inner) = item {
            collect_unread_rows(inner, ids);
        }
    }
}

fn strip_unread_rows(model: &AppModel, unread: &HashSet<NodeId>) -> AppModel {
    let mut stripped = model.clone();
    stripped.truncated = None;
    for window in &mut stripped.windows {
        strip_rows_in_block(&mut window.body, unread);
    }
    if let Some(menubar) = stripped.menubar.as_mut() {
        strip_rows_in_block(menubar, unread);
    }
    stripped
}

fn strip_rows_in_block(block: &mut Block, unread: &HashSet<NodeId>) {
    if unread.contains(&block.id) {
        block.items.clear();
        block.rows_below = None;
        return;
    }
    for item in &mut block.items {
        if let Item::Block(inner) = item {
            strip_rows_in_block(inner, unread);
        }
    }
}

fn row_container_block(block: &Block) -> bool {
    match &block.kind {
        BlockKind::Row => true,
        BlockKind::List | BlockKind::Table | BlockKind::Outline => true,
        BlockKind::Other(role) => crate::tree::roles::is_row_container_role(role),
        _ => false,
    }
}

fn target_in_row_container(model: &AppModel, target: NodeId) -> bool {
    model
        .windows
        .iter()
        .any(|window| block_has_row_target(&window.body, target, false))
        || model
            .menubar
            .as_ref()
            .is_some_and(|menu| block_has_row_target(menu, target, false))
}

fn block_has_row_target(block: &Block, target: NodeId, inside_rows: bool) -> bool {
    let row_container = match &block.kind {
        BlockKind::Row => true,
        BlockKind::List | BlockKind::Table | BlockKind::Outline => true,
        BlockKind::Other(role) => crate::tree::roles::is_row_container_role(role),
        _ => false,
    };
    let inside_rows = inside_rows || row_container;
    if block.id == target {
        return inside_rows;
    }
    block.items.iter().any(|item| match item {
        Item::Block(inner) => block_has_row_target(inner, target, inside_rows),
        Item::Control(control) => control.id == target && inside_rows,
        Item::Text(text) => text.id == target && inside_rows,
    })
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
#[path = "action_settle_probe_tests.rs"]
mod probe_tests;
#[cfg(test)]
#[path = "action_settle_rows_tests.rs"]
mod rows_tests;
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
