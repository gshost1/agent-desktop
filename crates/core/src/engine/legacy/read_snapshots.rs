use super::{
    read_retry,
    window_inventory::{self, WindowInventory},
    window_read::WindowRead,
};
use crate::engine::model::{
    project::project, project_request::ProjectRequest, window_source::WindowSource,
};
use crate::locator::live_locator::{ObservationRequest, ObservationRoot, materialize_refmap};
use crate::snapshot::{SnapshotResult, build_for_owners_scanned};
use crate::wait::deadline::enter_scope;
use crate::{
    AccessibilityNode, AppModel, Deadline, EngineError, ErrorCode, NodeId, PlatformAdapter,
    SURFACE_RESOLUTION_TIMEOUT_KIND, SnapshotOwner, TreeOptions, Truncation, WindowKind,
    WindowSummary,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

const BUSY_READ_CAP: Duration = Duration::from_secs(3);
const RETURN_RESERVE: Duration = Duration::from_millis(250);

pub(super) struct WindowSnapshots<'a> {
    pub(super) captured: Vec<(&'a WindowSummary, &'a str, SnapshotResult)>,
    pub(super) inaccessible: Vec<NodeId>,
    pub(super) truncated: Option<Truncation>,
    pub(super) locator_scan_complete: bool,
    pub(super) locator_scan_ambiguous: bool,
    pub(super) ephemeral: bool,
}

pub(super) fn read<'a>(
    adapter: &dyn PlatformAdapter,
    inventory: &'a WindowInventory,
    selection: WindowRead<'_>,
    deadline: Deadline,
    force_renderer_accessibility: bool,
) -> Result<WindowSnapshots<'a>, EngineError> {
    let allow_fallback = matches!(selection, WindowRead::Observation(_));
    let skip_inaccessible = matches!(
        selection,
        WindowRead::OnScreen | WindowRead::OnScreenScan { .. } | WindowRead::OnScreenForAction
    );
    let remaining = deadline.remaining();
    let initial_deadline = deadline.capped(remaining - RETURN_RESERVE.min(remaining / 4));
    let scan = selection.deferred_scan();
    let scan_requested = scan.is_some();
    let mut locator_scan_complete = scan_requested;
    let mut locator_scan_ambiguous = false;
    let mut rows_unread = false;
    let selected = selection.select(&inventory.summaries)?;
    let options = TreeOptions {
        include_bounds: true,
        max_depth: crate::refs::resolve_saved_ref::WHOLE_WINDOW_DEPTH,
        force_renderer_accessibility,
        ..TreeOptions::default()
    };
    let mut captured = Vec::with_capacity(selected.len());
    let mut inaccessible = Vec::new();
    let mut first_inaccessible = None;
    let mut truncated = None;
    for summary in selected {
        let window_id = &inventory
            .bindings
            .iter()
            .find(|binding| binding.id == summary.id)
            .ok_or_else(window_inventory::missing_window)?
            .window_id;
        let owner = inventory
            .infos
            .iter()
            .find(|info| &info.id == window_id)
            .ok_or_else(window_inventory::missing_window)?;
        let mut last_retry_reason = None;
        let mut busy_deadline = None;
        let snapshot = read_retry::until_with_retry_budget(
            initial_deadline,
            "snapshot_retry",
            |attempt| {
                let _scope = enter_scope(Some(attempt));
                build_for_owners_scanned(
                    adapter,
                    &options,
                    vec![SnapshotOwner::Window(owner.clone())],
                    attempt,
                    scan.clone(),
                )
                .map_err(|error| error.into_adapter_error())
            },
            |budget, error| {
                if read_retry::cg_stalled_adapter(error) {
                    return budget.capped(Duration::ZERO);
                }
                if !allow_fallback || error.code == ErrorCode::AppNotFound {
                    return budget;
                }
                let kind = match read_retry::timeout_kind(error) {
                    Some(SURFACE_RESOLUTION_TIMEOUT_KIND) => SURFACE_RESOLUTION_TIMEOUT_KIND,
                    _ => "app_unresponsive",
                };
                last_retry_reason = Some(format!("{kind}: {}", error.message));
                *busy_deadline.get_or_insert_with(|| {
                    budget.capped(BUSY_READ_CAP.min(deadline.remaining() / 2))
                })
            },
        );
        match snapshot {
            Ok(snapshot) => {
                locator_scan_complete &= !scan_requested || snapshot.notes.locator_scan_complete;
                locator_scan_ambiguous |= snapshot.notes.locator_scan_ambiguous;
                rows_unread |= snapshot.notes.rows_unread;
                captured.push((summary, window_id.as_str(), snapshot));
            }
            Err(error)
                if skip_inaccessible
                    && error.code == ErrorCode::ActionNotSupported
                    && error
                        .details
                        .as_ref()
                        .and_then(|details| details["kind"].as_str())
                        == Some("window_without_accessibility_element") =>
            {
                inaccessible.push(summary.id);
                first_inaccessible.get_or_insert(error);
            }
            Err(error) => {
                if read_retry::cg_stalled_adapter(&error) {
                    return Err(error.into());
                }
                if deadline.is_expired()
                    || busy_deadline.is_none_or(|budget| !budget.is_expired())
                    || error.code == ErrorCode::AppNotFound
                {
                    return Err(error.into());
                }
                let Some(reason) = last_retry_reason
                    .filter(|_| read_retry::retryable(&error) || error.code == ErrorCode::Timeout)
                else {
                    return Err(error.into());
                };
                truncated = Some(Truncation {
                    nodes_read: 0,
                    reason,
                });
                captured.clear();
                break;
            }
        }
    }
    if captured.is_empty()
        && let Some(error) = first_inaccessible
    {
        return Err(error.into());
    }
    let scan_incomplete = captured.iter().any(|(_, _, snapshot)| !snapshot.complete);
    let ephemeral = ephemeral_read(rows_unread, scan_requested, scan_incomplete);
    Ok(WindowSnapshots {
        captured,
        inaccessible,
        truncated: truncated.clone(),
        locator_scan_complete: scan_requested && locator_scan_complete && truncated.is_none(),
        locator_scan_ambiguous: scan_requested && locator_scan_ambiguous && truncated.is_none(),
        ephemeral,
    })
}

pub(super) fn read_root_subtree(
    adapter: &dyn PlatformAdapter,
    app: &super::live_app::LiveApp,
    state: &mut super::app_state::LegacyAppState,
    root: NodeId,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    let entry = state
        .entry(root)
        .cloned()
        .ok_or_else(super::locate::stale)?;
    let handle = adapter
        .resolve_element_strict(&entry, deadline)
        .map_err(EngineError::from)?;
    let options = TreeOptions {
        include_bounds: true,
        max_depth: crate::refs::resolve_saved_ref::WHOLE_WINDOW_DEPTH,
        ..TreeOptions::default()
    };
    let observation_root = ObservationRoot::Element {
        handle: &handle,
        entry: &entry,
        root_ref: None,
    };
    let request = ObservationRequest::snapshot(&options, deadline).validate()?;
    let mut observed = crate::tree::renderer_accessibility::observe_tree(
        adapter,
        observation_root,
        &request,
        None,
    )
    .map_err(|error| crate::AdapterError::internal(error.to_string()))?;
    let (refmap, refs_complete) =
        materialize_refmap(&mut observed, &crate::LocatorQuery::default(), None)?;
    let (tree, mut complete, nodes_read) = observed.into_accessibility_tree_partial()?;
    complete &= refs_complete;
    if !complete {
        return Err(EngineError {
            code: crate::RefusalCode::Timeout,
            message: "the root subtree read was incomplete".into(),
            candidates: Vec::new(),
            details: None,
        });
    }
    let wrapper = AccessibilityNode {
        ref_id: None,
        role: "group".into(),
        identity: Default::default(),
        presentation: Default::default(),
        children_count: None,
        subtree_truncated: false,
        children: vec![tree],
    };
    let window = state.window_for_node(root).unwrap_or(root);
    let previous = state.history.latest();
    let source = previous.and_then(|model| model.windows.iter().find(|known| known.id == window));
    let key = entry
        .source
        .source_window_id
        .clone()
        .unwrap_or_else(|| format!("root-{}", root.0));
    let projection = project(
        ProjectRequest {
            app: app.id.clone(),
            version: previous.map_or(0, |model| model.version),
            windows: vec![WindowSource {
                root: &wrapper,
                key,
                kind: source.map_or(WindowKind::Window, |window| window.kind),
                title: source.map_or_else(|| "Window".into(), |window| window.title.clone()),
                on_screen: source.is_none_or(|window| window.on_screen),
            }],
            menubar: None,
            truncated: None,
        },
        &mut super::window_ids::WindowIds {
            table: &mut state.table,
            window,
            root_assigned: false,
        },
    )?;
    if nodes_read == 0 {
        return Err(EngineError {
            code: crate::RefusalCode::Timeout,
            message: "the root subtree read observed no nodes".into(),
            candidates: Vec::new(),
            details: None,
        });
    }
    let model = projection.model.clone();
    let mut bindings = Vec::new();
    let mut descriptions = BTreeMap::new();
    collect_root_bindings(
        &projection,
        &refmap,
        &wrapper.children[0],
        &mut bindings,
        &mut descriptions,
    );
    super::merge_refs::update(
        state,
        &model,
        &super::merge_refs::RootFreshness {
            refreshed: HashSet::new(),
            incomplete: HashSet::from([window]),
        },
        bindings,
        descriptions,
    );
    Ok(model)
}

fn collect_root_bindings(
    projection: &crate::engine::model::projection::Projection,
    refmap: &crate::RefMap,
    tree: &AccessibilityNode,
    bindings: &mut Vec<super::ref_binding::RefBinding>,
    descriptions: &mut BTreeMap<NodeId, super::locator_description::LocatorDescription>,
) {
    let mut nodes = HashMap::new();
    index_root_references(tree, &mut nodes);
    let mut supplies_names = HashSet::new();
    for (id, reference) in &projection.refs {
        let Some(node) = nodes.get(reference.as_str()) else {
            continue;
        };
        if super::locator_description::uses_fallback_name(node) {
            supplies_names.insert(*id);
        }
        if let Some(entry) = refmap.get(reference) {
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
            bindings.push(super::ref_binding::RefBinding { id: *id, entry });
        }
    }
    descriptions.extend(projection.descriptions.iter().map(|(id, text)| {
        (
            *id,
            super::locator_description::LocatorDescription {
                text: text.clone(),
                supplies_name: supplies_names.contains(id),
            },
        )
    }));
}

fn index_root_references<'a>(
    node: &'a AccessibilityNode,
    nodes: &mut HashMap<&'a str, &'a AccessibilityNode>,
) {
    if let Some(reference) = node.ref_id.as_deref() {
        nodes.insert(reference, node);
    }
    for child in &node.children {
        index_root_references(child, nodes);
    }
}

fn ephemeral_read(rows_unread: bool, scan_requested: bool, scan_incomplete: bool) -> bool {
    rows_unread || (scan_requested && scan_incomplete)
}

#[cfg(test)]
#[path = "read_snapshots_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "read_snapshots_ephemeral_tests.rs"]
mod ephemeral_tests;

#[cfg(test)]
#[path = "read_snapshots_regression_tests.rs"]
mod regression_tests;
