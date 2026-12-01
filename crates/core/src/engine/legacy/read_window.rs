use super::{
    app_state::LegacyAppState, model_walk, ref_binding::RefBinding, window_ids::WindowIds,
    window_inventory,
};
use crate::engine::{
    identity::rebind::rebind,
    model::{
        project::{mark_ambiguous, project},
        project_request::ProjectRequest,
        window_source::WindowSource,
    },
};
use crate::snapshot::SnapshotResult;
use crate::{
    AdapterError, AppId, AppInfo, AppModel, Block, BlockKind, Deadline, EngineError, NodeId,
    PlatformAdapter, TreeOptions, Truncation, WindowModel, WindowSummary,
};
use std::collections::HashSet;

pub(super) fn refresh(
    adapter: &dyn PlatformAdapter,
    app: &AppInfo,
    state: &mut LegacyAppState,
    window: Option<NodeId>,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    let infos = window_inventory::list(adapter, app, deadline)?;
    let summaries = window_inventory::bind(adapter, state, app, &infos, deadline)?;
    let selected = window_inventory::select(&summaries, window)?;
    let snapshot = selected
        .map(|summary| {
            let window_id = state
                .window_id(summary.id)
                .ok_or_else(window_inventory::missing_window)?;
            let options = TreeOptions {
                include_bounds: true,
                max_depth: crate::refs::resolve_saved_ref::WHOLE_WINDOW_DEPTH,
                ..TreeOptions::default()
            };
            let snapshot = crate::snapshot::build(
                adapter,
                &options,
                Some(&app.name),
                Some(window_id),
                deadline,
            )
            .map_err(|error| error.into_adapter_error())?;
            if !snapshot.owner.window().is_some_and(|owner| {
                owner.id == window_id && window_inventory::belongs_to(owner, app)
            }) {
                return Err(window_inventory::missing_window());
            }
            Ok(snapshot)
        })
        .transpose()?;
    let app = super::legacy_engine::app_id(app.clone())?;
    reconcile(state, app, &summaries, selected, snapshot)
}

fn reconcile(
    state: &mut LegacyAppState,
    app: AppId,
    summaries: &[WindowSummary],
    selected: Option<&WindowSummary>,
    snapshot: Option<SnapshotResult>,
) -> Result<AppModel, EngineError> {
    let previous = state.history.latest();
    let version = previous.map_or(0, |model| model.version);
    let mut model = AppModel {
        app,
        version,
        windows: Vec::new(),
        menubar: previous.and_then(|model| model.menubar.clone()),
        focused: None,
        truncated: None,
    };
    let mut refs = Vec::new();
    let mut observed = None;
    if let (Some(summary), Some(snapshot)) = (selected, snapshot.as_ref()) {
        let root = format!("{}:{}#0", snapshot.tree.role, summary.title);
        let projection = project(
            ProjectRequest {
                app: model.app.clone(),
                version,
                windows: vec![WindowSource {
                    root: &snapshot.tree,
                    kind: summary.kind,
                    title: summary.title.clone(),
                    on_screen: summary.on_screen,
                }],
                menubar: None,
                truncated: (!snapshot.complete).then(|| Truncation {
                    nodes_read: u32::try_from(snapshot.nodes_observed).unwrap_or(u32::MAX),
                    reason: "snapshot_incomplete".into(),
                }),
            },
            &mut WindowIds {
                table: &mut state.table,
                window: summary.id,
                root: &root,
                root_assigned: false,
            },
        );
        refs = projection.refs;
        model.truncated = projection.model.truncated;
        observed = projection.model.windows.into_iter().next();
        if let Some(window) = &mut observed {
            if summary.focused {
                model.focused = projection.model.focused;
            }
            window.id = summary.id;
            window.body.id = summary.id;
        }
    }
    for summary in summaries {
        let mut window = if let Some(window) = observed.take_if(|window| window.id == summary.id) {
            window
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
        && summaries
            .iter()
            .any(|summary| summary.id == window && summary.focused)
        && selected.is_none_or(|selected| selected.id != window)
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

    let mut keys = Vec::with_capacity(refs.len());
    for (id, reference) in refs {
        if let Some(key) = state.table.key_of(id) {
            keys.push((key.clone(), reference));
        }
    }
    if let Some(before) = previous {
        rebind(before, &mut model, &mut state.table);
    }
    super::merge_refs::update(
        state,
        &model,
        selected,
        keys.into_iter()
            .filter_map(|(key, reference)| {
                Some(RefBinding {
                    id: state.table.lookup(&key)?,
                    entry: snapshot.as_ref()?.refmap.get(&reference)?.clone(),
                })
            })
            .collect(),
    );
    if state.history.latest() != Some(&model) {
        model.version = version
            .checked_add(1)
            .ok_or_else(|| AdapterError::internal("Legacy model version exhausted"))?;
        state.history.push(model.clone());
    }
    Ok(model)
}

fn empty_window(summary: &WindowSummary) -> WindowModel {
    WindowModel {
        id: summary.id,
        kind: summary.kind,
        title: summary.title.clone(),
        on_screen: summary.on_screen,
        body: Block {
            id: summary.id,
            kind: BlockKind::Group,
            label: None,
            items: Vec::new(),
        },
    }
}
