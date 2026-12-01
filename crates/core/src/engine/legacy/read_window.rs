use super::{
    app_state::LegacyAppState,
    degraded_inventory,
    inventory_model::{self, empty_window},
    live_app::{LiveApp, before_verification},
    locate, locator_description, model_walk, read_menubar, read_retry,
    read_snapshots::{self, WindowSnapshots},
    ref_binding::RefBinding,
    window_ids::WindowIds,
    window_inventory::{self, WindowInventory},
    window_read::WindowRead,
};
use crate::engine::{
    identity::{read_scope::ReadScope, rebind::rebind},
    model::{
        project::{mark_ambiguous, project},
        project_request::ProjectRequest,
        projection::Projection,
        secret_text::without_secrets,
        window_source::WindowSource,
    },
};
use crate::snapshot::SnapshotResult;
use crate::{
    AccessibilityNode, AdapterError, Anchor, AppId, AppModel, Deadline, EngineError, EngineLocator,
    NodeId, PlatformAdapter, RefusalCode, Truncation,
};
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_STALE_READS: u32 = 3;

pub(super) fn refresh_locator(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    locator: &EngineLocator,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    locate::ensure_supported(locator)?;
    if state.observation_busy {
        if let EngineLocator::Match { within, after, .. } = locator
            && let Some(Anchor::Id { id }) = within.as_ref().or(after.as_ref())
            && let Some(window) = state.window_for_node(*id)
        {
            return refresh_or_default(adapter, app, state, Some(window), deadline);
        }
        return refresh_on_screen(adapter, app, state, deadline);
    }
    let window = state
        .history
        .latest()
        .and_then(|model| locate::locator_window_hint(model, &state.descriptions, locator));
    refresh_or_default(adapter, app, state, window, deadline)
}

pub(super) fn refresh_or_default(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    match refresh(adapter, app, state, window, deadline) {
        Err(error) if window.is_some() && error.code == RefusalCode::WindowNotFound => {
            refresh(adapter, app, state, None, deadline)
        }
        result => result,
    }
}

pub(super) fn refresh(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    refresh_with_focus(adapter, app, state, window, deadline).map(|(model, _)| model)
}

pub(super) fn refresh_with_focus(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<(AppModel, Option<NodeId>), EngineError> {
    read(adapter, app, state, WindowRead::One(window), deadline)
}

pub(super) fn refresh_on_screen(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    read(adapter, app, state, WindowRead::OnScreen, deadline).map(|(model, _)| model)
}

pub(super) fn read(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    selection: WindowRead<'_>,
    deadline: Deadline,
) -> Result<(AppModel, Option<NodeId>), EngineError> {
    let retain_known = matches!(selection, WindowRead::Observation(_));
    let can_degrade = retain_known || matches!(selection, WindowRead::AfterAction { .. });
    let inventory_deadline = if retain_known {
        before_verification(deadline)
    } else {
        deadline
    };
    let infos = if can_degrade {
        window_inventory::list_for_model(adapter, &app.info, inventory_deadline)
    } else {
        window_inventory::list(adapter, &app.info, deadline)
    };
    let infos = match infos {
        Err(error) if retain_known && read_retry::cg_stalled(&error) => {
            app.verify(adapter, deadline)?;
            return Ok(degraded_inventory::retain_known(adapter, app, state));
        }
        result => result?,
    };
    let inventory = window_inventory::bind(adapter, &mut state.table, &app.info, infos, deadline)?;
    let refresh_menubar = !matches!(selection, WindowRead::AfterAction { .. });
    let force_renderer_accessibility = state.renderer.request_accessibility(
        adapter,
        app,
        refresh_menubar && !inventory.summaries.is_empty(),
        deadline,
    );
    let snapshots = match read_snapshots::read(
        adapter,
        &inventory,
        selection,
        deadline,
        force_renderer_accessibility,
    ) {
        Err(error) if retain_known && read_retry::cg_stalled(&error) => {
            app.verify(adapter, deadline)?;
            return Ok(degraded_inventory::retain_known(adapter, app, state));
        }
        result => result?,
    };
    app.verify(adapter, deadline)?;
    let focused = inventory
        .summaries
        .iter()
        .find(|summary| summary.focused)
        .map(|summary| summary.id);
    if let Some(truncated) = snapshots.truncated {
        deadline.ensure_remaining()?;
        state.observation_busy = true;
        let model = inventory_model::truncated(app, state.history.latest(), &inventory, truncated);
        state.windows = inventory.bindings;
        return Ok((model, focused));
    }
    let menubar = if refresh_menubar {
        read_menubar::read(adapter, app, deadline, force_renderer_accessibility).ok()
    } else {
        None
    };
    let scope = ReadScope::windows(
        app.id.pid,
        snapshots
            .captured
            .iter()
            .map(|(_, key, _)| (*key).to_owned())
            .collect(),
    );
    let model = reconcile(state, app.id.clone(), &inventory, snapshots, menubar)?;
    state.observation_busy = false;
    state.windows = inventory.bindings;
    let keep = state.refs.iter().map(|binding| binding.id).collect();
    state
        .table
        .retain_after_read(&scope, &state.history, &keep, MAX_STALE_READS);
    Ok((model, focused))
}

fn reconcile(
    state: &mut LegacyAppState,
    app: AppId,
    inventory: &WindowInventory,
    snapshots: WindowSnapshots<'_>,
    menubar_read: Option<Option<SnapshotResult>>,
) -> Result<AppModel, EngineError> {
    let version = state.history.latest().map_or(0, |model| model.version);
    let mut model = AppModel {
        app,
        version,
        windows: Vec::new(),
        menubar: None,
        focused: None,
        truncated: None,
    };
    let mut bindings = Vec::new();
    let mut descriptions = BTreeMap::new();
    let mut observed = BTreeMap::new();
    let mut refreshed: HashSet<_> = snapshots.inaccessible.iter().copied().collect();
    let mut nodes_read = 0u32;
    let mut incomplete = false;
    for (summary, window_id, snapshot) in &snapshots.captured {
        let projection = project(
            ProjectRequest {
                app: model.app.clone(),
                version,
                windows: vec![WindowSource {
                    root: &snapshot.tree,
                    key: (*window_id).to_owned(),
                    kind: summary.kind,
                    title: summary.title.clone(),
                    on_screen: summary.on_screen,
                }],
                menubar: None,
                truncated: None,
            },
            &mut WindowIds {
                table: &mut state.table,
                window: summary.id,
                root_assigned: false,
            },
        )?;
        collect_bindings(
            &projection,
            snapshot,
            &without_secrets(&snapshot.tree),
            &mut bindings,
            &mut descriptions,
        );
        incomplete |= !snapshot.complete;
        nodes_read =
            nodes_read.saturating_add(u32::try_from(snapshot.nodes_observed).unwrap_or(u32::MAX));
        refreshed.insert(summary.id);
        if let Some(mut window) = projection.model.windows.into_iter().next() {
            if summary.focused {
                model.focused = projection.model.focused;
            }
            window.id = summary.id;
            window.body.id = summary.id;
            observed.insert(summary.id, window);
        }
    }
    if let Some(Some(snapshot)) = menubar_read {
        let safe_tree = without_secrets(&snapshot.tree);
        let projection = project(
            ProjectRequest {
                app: model.app.clone(),
                version,
                windows: Vec::new(),
                menubar: Some(&safe_tree),
                truncated: None,
            },
            &mut state.table,
        )?;
        collect_bindings(
            &projection,
            &snapshot,
            &safe_tree,
            &mut bindings,
            &mut descriptions,
        );
        model.menubar = projection.model.menubar;
        refreshed.extend(model.menubar.as_ref().map(|bar| bar.id));
    } else if menubar_read.is_none() {
        model.menubar = state
            .history
            .latest()
            .and_then(|model| model.menubar.clone());
    }
    model.truncated = incomplete.then(|| Truncation {
        nodes_read,
        reason: "snapshot_incomplete".into(),
    });
    let previous = state.history.latest();
    for summary in &inventory.summaries {
        let mut window = if let Some(window) = observed.remove(&summary.id) {
            window
        } else if snapshots.inaccessible.contains(&summary.id) {
            empty_window(summary)
        } else {
            previous
                .and_then(|model| model.windows.iter().find(|window| window.id == summary.id))
                .cloned()
                .unwrap_or_else(|| empty_window(summary))
        };
        window.kind = summary.kind;
        window.title.clone_from(&summary.title);
        window.on_screen = summary.on_screen;
        model.windows.push(window);
    }

    if let Some(before) = previous
        && let Some(focused) = before.focused
        && let Some(window) = model_walk::window_of(before, focused)
        && inventory
            .summaries
            .iter()
            .any(|summary| summary.id == window && summary.focused)
        && !refreshed.contains(&window)
    {
        model.focused = Some(focused);
    }

    mark_ambiguous(&mut model);
    let rebound = previous.map_or_else(HashSet::new, |before| {
        let mut rebound = HashSet::new();
        model_walk::visit(before, |_, _, node| {
            if let model_walk::ModelNode::Control(control) = node
                && control.rebound
            {
                rebound.insert(control.id);
            }
        });
        rebound
    });
    for window in &mut model.windows {
        super::merge_refs::preserve_rebound(&mut window.body.items, &rebound);
    }

    let renames = previous
        .map(|before| rebind(before, &mut model, &mut state.table))
        .unwrap_or_default();
    for binding in &mut bindings {
        binding.id = renames.get(&binding.id).copied().unwrap_or(binding.id);
    }
    let descriptions = descriptions
        .into_iter()
        .map(|(id, description)| (renames.get(&id).copied().unwrap_or(id), description))
        .collect();
    super::merge_refs::update(state, &model, &refreshed, bindings, descriptions);
    if state.history.latest() != Some(&model) {
        model.version = version
            .checked_add(1)
            .ok_or_else(|| AdapterError::internal("Legacy model version exhausted"))?;
    }
    state.history.push(model.clone());
    Ok(model)
}

fn collect_bindings(
    projection: &Projection,
    snapshot: &SnapshotResult,
    safe_tree: &AccessibilityNode,
    bindings: &mut Vec<RefBinding>,
    descriptions: &mut BTreeMap<NodeId, locator_description::LocatorDescription>,
) {
    let mut nodes = HashMap::new();
    index_references(safe_tree, &mut nodes);
    let mut supplies_names = HashSet::new();
    for (id, reference) in &projection.refs {
        let Some(node) = nodes.get(reference.as_str()) else {
            continue;
        };
        if locator_description::uses_fallback_name(node) {
            supplies_names.insert(*id);
        }
        if let Some(entry) = snapshot.refmap.get(reference) {
            let mut entry = entry.clone();
            entry.identity.name = entry.identity.name.filter(|_| node.identity.name.is_some());
            entry.identity.description = entry
                .identity
                .description
                .filter(|_| node.identity.description.is_some());
            entry.identity.value = entry
                .identity
                .value
                .filter(|_| node.identity.value.is_some());
            bindings.push(RefBinding { id: *id, entry });
        }
    }
    descriptions.extend(projection.descriptions.iter().map(|(id, text)| {
        (
            *id,
            locator_description::LocatorDescription {
                text: text.clone(),
                supplies_name: supplies_names.contains(id),
            },
        )
    }));
}

fn index_references<'a>(
    node: &'a AccessibilityNode,
    nodes: &mut HashMap<&'a str, &'a AccessibilityNode>,
) {
    if let Some(reference) = node.ref_id.as_deref() {
        nodes.insert(reference, node);
    }
    for child in &node.children {
        index_references(child, nodes);
    }
}

#[cfg(test)]
#[path = "read_window_tests.rs"]
mod tests;
