use super::item_walk::for_each_control_mut;
use super::project_request::ProjectRequest;
use super::projection::Projection;
use super::projector::{Projector, escape_segment};
use super::secret_text::without_secrets;
use super::window_source::WindowSource;
use crate::{AdapterError, AppModel, Block, BlockKind, IdAssigner, Item, WindowKind, WindowModel};
use std::collections::HashMap;

fn window_kind_word(kind: WindowKind) -> &'static str {
    match kind {
        WindowKind::Window => "window",
        WindowKind::Sheet => "sheet",
        WindowKind::Dialog => "dialog",
        WindowKind::Alert => "alert",
        WindowKind::Popover => "popover",
        WindowKind::Menu => "menu",
    }
}

fn project_window(
    projector: &mut Projector<'_>,
    source: &WindowSource<'_>,
    path: &str,
) -> Result<WindowModel, AdapterError> {
    let claims = projector.claims_focus(source.root);
    let id = projector.claim_id(source.root, path)?;
    if claims {
        projector.set_focused(Some(id));
    }
    let items = projector.visit_children(source.root, path, &mut Vec::new())?;
    Ok(WindowModel {
        id,
        kind: source.kind,
        title: source.title.clone(),
        on_screen: source.on_screen,
        body: Block {
            id,
            kind: BlockKind::Group,
            label: None,
            items,
            rows_below: None,
        },
    })
}

fn controls_of(model: &mut AppModel) -> Vec<&mut Vec<Item>> {
    let mut lists: Vec<&mut Vec<Item>> = model
        .windows
        .iter_mut()
        .map(|window| &mut window.body.items)
        .collect();
    if let Some(menubar) = model.menubar.as_mut() {
        lists.push(&mut menubar.items);
    }
    lists
}

/// Marks every control whose stable key occurs more than once in the model as ambiguous.
pub(crate) fn mark_ambiguous(model: &mut AppModel) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for items in controls_of(model) {
        for_each_control_mut(items, &mut |control| {
            *counts.entry(control.stable.key.clone()).or_insert(0) += 1;
        });
    }
    for items in controls_of(model) {
        for_each_control_mut(items, &mut |control| {
            control.stable.ambiguous = counts.get(&control.stable.key).copied().unwrap_or(0) > 1;
        });
    }
}

/// Projects one app's windows and menubar into the elided model, assigning every id through `ids`.
pub(crate) fn project(
    request: ProjectRequest<'_>,
    ids: &mut dyn IdAssigner,
) -> Result<Projection, AdapterError> {
    let app_scope = request
        .app
        .bundle_id
        .clone()
        .unwrap_or_else(|| request.app.name.clone());
    let mut projector = Projector::new(request.app.pid, ids);
    let mut counts: HashMap<(String, String), usize> = HashMap::new();
    let mut windows = Vec::new();
    for source in &request.windows {
        let slot = counts
            .entry((source.root.role.clone(), source.key.clone()))
            .or_insert(0);
        let path = format!(
            "{}:{}#{}",
            escape_segment(&source.root.role),
            escape_segment(&source.key),
            slot
        );
        *slot += 1;
        projector.set_scope(format!(
            "{app_scope}|{}:{}",
            window_kind_word(source.kind),
            source.key
        ));
        let safe_root = without_secrets(source.root);
        let safe_source = WindowSource {
            root: safe_root.as_ref(),
            key: source.key.clone(),
            kind: source.kind,
            title: source.title.clone(),
            on_screen: source.on_screen,
        };
        windows.push(project_window(&mut projector, &safe_source, &path)?);
    }
    projector.set_scope(format!("{app_scope}|menubar"));
    let menubar = request
        .menubar
        .map(|node| projector.menubar(node))
        .transpose()?;
    let (refs, descriptions, focused) = projector.finish();
    let mut model = AppModel {
        app: request.app,
        version: request.version,
        windows,
        menubar,
        focused,
        truncated: request.truncated,
    };
    mark_ambiguous(&mut model);
    Ok(Projection {
        model,
        refs,
        descriptions,
    })
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
