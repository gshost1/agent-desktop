use super::{
    app_state::LegacyAppState,
    degraded_inventory::CG_STALL_REASON,
    inventory_model::empty_window,
    locator_description, model_walk,
    read_snapshots::WindowSnapshots,
    ref_binding::RefBinding,
    window_ids::WindowIds,
    window_inventory::{WindowInventory, kind_from_role},
};
use crate::engine::{
    identity::{node_table::NodeTable, rebind::rebind},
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
    AccessibilityNode, AdapterError, AppId, AppModel, EngineError, NodeId, Truncation, WindowKind,
};
use std::collections::{BTreeMap, HashMap, HashSet};

struct Reconciled {
    model: AppModel,
    bindings: Vec<RefBinding>,
    descriptions: BTreeMap<NodeId, locator_description::LocatorDescription>,
    refreshed: HashSet<NodeId>,
}

struct ReconcileInput<'a> {
    previous: Option<&'a AppModel>,
    table: &'a mut NodeTable,
    app: AppId,
    inventory: &'a WindowInventory,
    snapshots: WindowSnapshots<'a>,
    menubar_read: Option<Option<SnapshotResult>>,
}

pub(super) fn reconcile(
    state: &mut LegacyAppState,
    app: AppId,
    inventory: &WindowInventory,
    snapshots: WindowSnapshots<'_>,
    menubar_read: Option<Option<SnapshotResult>>,
) -> Result<AppModel, EngineError> {
    let mut parts = assemble(ReconcileInput {
        previous: state.history.latest(),
        table: &mut state.table,
        app,
        inventory,
        snapshots,
        menubar_read,
    })?;
    super::merge_refs::update(
        state,
        &parts.model,
        &parts.refreshed,
        parts.bindings,
        parts.descriptions,
    );
    parts.model = stamp_version(parts.model, state.history.latest())?;
    state.history.push(parts.model.clone());
    Ok(parts.model)
}

pub(super) fn reconcile_ephemeral(
    previous: Option<&AppModel>,
    table: &mut NodeTable,
    app: AppId,
    inventory: &WindowInventory,
    snapshots: WindowSnapshots<'_>,
) -> Result<AppModel, EngineError> {
    let parts = assemble(ReconcileInput {
        previous,
        table,
        app,
        inventory,
        snapshots,
        menubar_read: None,
    })?;
    stamp_version(parts.model, previous)
}

fn stamp_version(mut model: AppModel, latest: Option<&AppModel>) -> Result<AppModel, EngineError> {
    if latest != Some(&model) {
        model.version = model
            .version
            .checked_add(1)
            .ok_or_else(|| AdapterError::internal("Legacy model version exhausted"))?;
    }
    Ok(model)
}

fn assemble(input: ReconcileInput<'_>) -> Result<Reconciled, EngineError> {
    let version = input.previous.map_or(0, |model| model.version);
    let mut model = AppModel {
        app: input.app,
        version,
        windows: Vec::new(),
        menubar: None,
        focused: None,
        truncated: None,
    };
    let mut bindings = Vec::new();
    let mut descriptions = BTreeMap::new();
    let mut observed = BTreeMap::new();
    let mut refreshed: HashSet<_> = input.snapshots.inaccessible.iter().copied().collect();
    let mut nodes_read = 0u32;
    let mut incomplete = false;
    for (summary, window_id, snapshot) in &input.snapshots.captured {
        let kind = if input.inventory.accessibility_only
            && !input.inventory.native_kinds.contains(&summary.id)
        {
            input
                .previous
                .and_then(|model| {
                    model
                        .windows
                        .iter()
                        .find(|window| window.id == summary.id)
                        .map(|window| window.kind)
                })
                .or_else(|| {
                    kind_from_role(&snapshot.tree.role).filter(|kind| *kind != WindowKind::Window)
                })
                .unwrap_or(summary.kind)
        } else {
            summary.kind
        };
        let projection = project(
            ProjectRequest {
                app: model.app.clone(),
                version,
                windows: vec![WindowSource {
                    root: &snapshot.tree,
                    key: (*window_id).to_owned(),
                    kind,
                    title: summary.title.clone(),
                    on_screen: summary.on_screen,
                }],
                menubar: None,
                truncated: None,
            },
            &mut WindowIds {
                table: &mut *input.table,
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
    if let Some(Some(snapshot)) = input.menubar_read {
        let safe_tree = without_secrets(&snapshot.tree);
        let projection = project(
            ProjectRequest {
                app: model.app.clone(),
                version,
                windows: Vec::new(),
                menubar: Some(&safe_tree),
                truncated: None,
            },
            &mut *input.table,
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
    } else if input.menubar_read.is_none() {
        model.menubar = input.previous.and_then(|model| model.menubar.clone());
    }
    model.truncated = (incomplete || input.inventory.accessibility_only).then(|| Truncation {
        nodes_read,
        reason: if input.inventory.accessibility_only {
            CG_STALL_REASON
        } else {
            "snapshot_incomplete"
        }
        .into(),
    });
    for summary in &input.inventory.summaries {
        let mut window = if let Some(window) = observed.remove(&summary.id) {
            window
        } else {
            let known = input
                .previous
                .and_then(|model| model.windows.iter().find(|window| window.id == summary.id));
            if input.snapshots.inaccessible.contains(&summary.id) {
                let mut window = empty_window(summary);
                if input.inventory.accessibility_only
                    && let Some(known) = known
                {
                    window.kind = known.kind;
                }
                window
            } else {
                known.cloned().unwrap_or_else(|| empty_window(summary))
            }
        };
        if !input.inventory.accessibility_only {
            window.kind = summary.kind;
        }
        window.title.clone_from(&summary.title);
        window.on_screen = summary.on_screen;
        model.windows.push(window);
    }
    if input.inventory.accessibility_only
        && let Some(before) = input.previous
    {
        model.windows.extend(
            before
                .windows
                .iter()
                .filter(|window| {
                    !input
                        .inventory
                        .summaries
                        .iter()
                        .any(|summary| summary.id == window.id)
                })
                .cloned(),
        );
    }

    if let Some(before) = input.previous
        && let Some(focused) = before.focused
        && let Some(window) = model_walk::window_of(before, focused)
        && input
            .inventory
            .summaries
            .iter()
            .any(|summary| summary.id == window && summary.focused)
        && !refreshed.contains(&window)
    {
        model.focused = Some(focused);
    }

    mark_ambiguous(&mut model);
    let rebound = input.previous.map_or_else(HashSet::new, |before| {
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

    let renames = input
        .previous
        .map(|before| rebind(before, &mut model, &mut *input.table))
        .unwrap_or_default();
    for binding in &mut bindings {
        binding.id = renames.get(&binding.id).copied().unwrap_or(binding.id);
    }
    let descriptions: BTreeMap<_, _> = descriptions
        .into_iter()
        .map(|(id, description)| (renames.get(&id).copied().unwrap_or(id), description))
        .collect();
    Ok(Reconciled {
        model,
        bindings,
        descriptions,
        refreshed,
    })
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
