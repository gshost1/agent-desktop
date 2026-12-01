use super::{
    app_state::LegacyAppState, live_app::LiveApp, locate, locator_description, model_walk,
    ref_binding::RefBinding, window_ids::WindowIds, window_inventory,
};
use crate::engine::{
    identity::{read_scope::ReadScope, rebind::rebind},
    model::{
        project::{mark_ambiguous, project},
        project_request::ProjectRequest,
        window_source::WindowSource,
    },
};
use crate::snapshot::SnapshotResult;
use crate::{
    AdapterError, AppId, AppModel, Block, BlockKind, Deadline, EngineError, EngineLocator, NodeId,
    PlatformAdapter, RefusalCode, TreeOptions, Truncation, WindowModel, WindowSummary,
};
use std::collections::HashSet;

const MAX_STALE_READS: u32 = 3;

pub(super) fn refresh_locator(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    state: &mut LegacyAppState,
    locator: &EngineLocator,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    locate::ensure_supported(locator)?;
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
    let infos = window_inventory::list(adapter, &app.info, deadline)?;
    let summaries = window_inventory::bind(adapter, state, &app.info, &infos, deadline)?;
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
                Some(&app.info.name),
                Some(window_id),
                deadline,
            )
            .map_err(|error| error.into_adapter_error())?;
            if !snapshot.owner.window().is_some_and(|owner| {
                owner.id == window_id && window_inventory::belongs_to(owner, &app.info)
            }) {
                return Err(window_inventory::missing_window());
            }
            Ok(snapshot)
        })
        .transpose()?;
    app.verify(adapter, deadline)?;
    let model = reconcile(state, app.id.clone(), &summaries, selected, snapshot)?;
    let window_keys = selected
        .and_then(|summary| state.window_id(summary.id))
        .map(str::to_owned)
        .into_iter()
        .collect();
    let scope = ReadScope::windows(app.id.pid, window_keys);
    let keep = state.refs.iter().map(|binding| binding.id).collect();
    state
        .table
        .retain_after_read(&scope, &state.history, &keep, MAX_STALE_READS);
    let focused = summaries.iter().find(|summary| summary.focused);
    Ok((model, focused.map(|summary| summary.id)))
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
    let mut projected_descriptions = Vec::new();
    let mut observed = None;
    if let (Some(summary), Some(snapshot)) = (selected, snapshot.as_ref()) {
        let key = state
            .window_id(summary.id)
            .ok_or_else(window_inventory::missing_window)?
            .to_owned();
        let projection = project(
            ProjectRequest {
                app: model.app.clone(),
                version,
                windows: vec![WindowSource {
                    root: &snapshot.tree,
                    key,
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
                root_assigned: false,
            },
        )?;
        refs = projection.refs;
        projected_descriptions = projection.descriptions;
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

    let renames = previous
        .map(|before| rebind(before, &mut model, &mut state.table))
        .unwrap_or_default();
    let mut bindings = Vec::new();
    let mut supplies_names = HashSet::new();
    if let Some(snapshot) = snapshot {
        let fallback_names = locator_description::references_using_fallback_names(&snapshot.tree);
        for (id, reference) in refs {
            let id = renames.get(&id).copied().unwrap_or(id);
            if fallback_names.contains(reference.as_str()) {
                supplies_names.insert(id);
            }
            if let Some(entry) = snapshot.refmap.get(&reference) {
                bindings.push(RefBinding {
                    id,
                    entry: entry.clone(),
                });
            }
        }
    }
    let descriptions = projected_descriptions
        .into_iter()
        .map(|(id, text)| {
            let id = renames.get(&id).copied().unwrap_or(id);
            (
                id,
                locator_description::LocatorDescription {
                    text,
                    supplies_name: supplies_names.contains(&id),
                },
            )
        })
        .collect();
    super::merge_refs::update(state, &model, selected, bindings, descriptions);
    if state.history.latest() != Some(&model) {
        model.version = version
            .checked_add(1)
            .ok_or_else(|| AdapterError::internal("Legacy model version exhausted"))?;
    }
    state.history.push(model.clone());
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
            rows_below: None,
        },
    }
}

#[cfg(test)]
#[path = "read_window_tests.rs"]
mod tests;
