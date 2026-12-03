mod arena;
mod child_page;
pub(crate) mod child_read;
mod child_read_at;
pub(crate) mod child_read_budget;
pub(crate) mod child_read_plan;
mod child_read_status;
mod child_read_telemetry;
pub(crate) mod child_source;
mod child_source_availability;
mod child_values_read;
mod deferred_list;
mod deferred_scan;
mod deferred_scan_read;
mod deferred_scan_value;
mod evidence_fields;
mod node_evidence;
pub(crate) mod node_read;
pub(crate) mod node_read_context;
pub(crate) mod read_error;
mod traversal;

use crate::tree::AXElement;
use crate::tree::resolve::resolve_focused::focused_surface_of;
use agent_desktop_core::{
    AdapterError, EngineTiming, ErrorCode, ObservationRequest, ObservationRoot, ObservationSource,
    ObservedTree, SnapshotSurface,
};
use serde_json::json;

struct ResolvedRoot {
    element: AXElement,
    source: ObservationSource,
    context: crate::tree::TreeBuildContext,
    pid: i32,
    process_instance: Option<String>,
    activation_eligible: bool,
}

/// Whether the walk ran out of tree before it ran out of depth budget, which is
/// what makes an absent renderer surface a conclusion rather than a guess. A
/// depth-clamped observation stops above the web content by design, so its
/// empty result says nothing about whether the renderer is activated — treating
/// it as evidence made every shallow snapshot of a Chromium application demand
/// an activation it did not need, then re-walk the tree until the deadline
/// expired. Reaching the cap is inconclusive either way: the tree may have
/// ended exactly there or been cut, and nothing observed can distinguish them.
fn observation_reached_tree_end(
    stats: &agent_desktop_core::LocatorStats,
    request: &ObservationRequest,
) -> bool {
    stats.traversal.max_logical_depth < request.max_logical_depth
}

pub(crate) fn observe_tree(
    root: ObservationRoot<'_>,
    request: &ObservationRequest,
) -> Result<ObservedTree, AdapterError> {
    let request = request.clone().validate()?;
    let deadline = crate::tree::locator_deadline::from_operation(request.deadline)?;
    let process_owner_surface = matches!(
        request.surface,
        SnapshotSurface::Window | SnapshotSurface::MenuBarExtras
    ) && matches!(root, ObservationRoot::Window(window) if window.is_process_owner());
    if (matches!(
        request.surface,
        SnapshotSurface::Menu | SnapshotSurface::Menubar
    ) && !matches!(root, ObservationRoot::Element { .. }))
        || process_owner_surface
    {
        let (pid, instance) = match root {
            ObservationRoot::Application { app, .. } => (app.pid, app.process_instance.as_deref()),
            ObservationRoot::Window(window) => (window.pid, window.process_instance.as_deref()),
            ObservationRoot::Element { .. } => {
                return Err(AdapterError::internal("Invalid menu observation root"));
            }
        };
        let instance = instance.ok_or_else(|| {
            AdapterError::stale_ref_because("Application has no process instance identity")
        })?;
        let identity = crate::system::process::process_identity::require_core(
            &agent_desktop_core::ProcessIdentity::new(pid, instance),
        )?;
        return crate::tree::app_menu::observe(identity, deadline, || {
            observe_tree_once(root, &request, deadline)
        });
    }
    observe_tree_once(root, &request, deadline)
}

fn observe_tree_once(
    root: ObservationRoot<'_>,
    request: &ObservationRequest,
    deadline: std::time::Instant,
) -> Result<ObservedTree, AdapterError> {
    let resolved = resolve_root(root, request, deadline)?;
    let (tree, renderer_ready, stats) =
        traversal::LocatorTraversal::new(request, resolved.context, deadline)
            .build(resolved.element, resolved.source)?;
    tracing::debug!(?stats, "tree: native observation completed");
    let looked_deep_enough = observation_reached_tree_end(&stats, request);
    if renderer_ready || (resolved.activation_eligible && tree.is_complete()) {
        if let Some(instance) = resolved.process_instance.as_deref() {
            if crate::tree::renderer_probe::activation_required(
                resolved.pid,
                instance,
                renderer_ready,
                tree.is_complete() && looked_deep_enough,
                deadline,
            )? {
                return Err(renderer_activation_required(resolved.pid, stats));
            }
        }
    }
    Ok(tree)
}

fn renderer_activation_required(pid: i32, stats: agent_desktop_core::LocatorStats) -> AdapterError {
    let mut error = AdapterError::renderer_accessibility_activation_required(
        "The application requires accessibility activation before its surface is ready",
    );
    if let Some(details) = error
        .details
        .as_mut()
        .and_then(serde_json::Value::as_object_mut)
    {
        details.insert("pid".into(), json!(pid));
        details.insert("complete".into(), json!(true));
        details.insert("renderer_ready".into(), json!(false));
        details.insert("query_stats".into(), json!(stats));
    }
    error
}

fn resolve_root(
    root: ObservationRoot<'_>,
    request: &ObservationRequest,
    deadline: std::time::Instant,
) -> Result<ResolvedRoot, AdapterError> {
    let _timing = EngineTiming::until("surface_resolution", deadline);
    let source = ObservationSource::from_root(&root, request.surface);
    match root {
        ObservationRoot::Application { app, .. } => {
            let pid = crate::system::process::process_identity::to_pid_t(app.pid)?;
            let element = match request.surface {
                SnapshotSurface::Menu => crate::tree::app_menu::require_root(
                    crate::tree::app_menu::root_for_pid(pid, SnapshotSurface::Menu, deadline),
                    SnapshotSurface::Menu,
                    "No open menu",
                )?,
                SnapshotSurface::Menubar => crate::tree::app_menu::require_root(
                    crate::tree::app_menu::root_for_pid(pid, SnapshotSurface::Menubar, deadline),
                    SnapshotSurface::Menubar,
                    "No menu bar found",
                )?,
                _ => return Err(AdapterError::not_supported("application snapshot surface")),
            };
            let context =
                crate::tree::TreeBuildContext::for_pid_with_deadline(pid, true, deadline)?;
            Ok(ResolvedRoot {
                element,
                source,
                context,
                pid,
                process_instance: app.process_instance.clone(),
                activation_eligible: false,
            })
        }
        ObservationRoot::Window(window) => {
            let pid = crate::system::process::process_identity::to_pid_t(window.pid)?;
            let element = resolve_window_surface(window, request.surface, deadline)?;
            let context =
                crate::tree::TreeBuildContext::for_pid_with_deadline(pid, true, deadline)?
                    .child_context(window.bounds);
            Ok(ResolvedRoot {
                element,
                source,
                context,
                pid,
                process_instance: window.process_instance.clone(),
                activation_eligible: request.surface == SnapshotSurface::Window,
            })
        }
        ObservationRoot::Element {
            handle,
            entry,
            root_ref,
        } => {
            verify_process(entry.process.pid, entry.process.process_instance.as_deref())?;
            let pid = crate::system::process::process_identity::to_pid_t(entry.process.pid)?;
            let element = handle.downcast_ref::<AXElement>().cloned().ok_or_else(|| {
                AdapterError::new(
                    ErrorCode::StaleRef,
                    "Live locator root handle is null or no longer valid",
                )
                .with_suggestion("Refresh the source snapshot and retry the locator")
                .with_details(json!({
                    "kind": "locator_root_invalid",
                    "root_ref": root_ref,
                }))
            })?;
            let context =
                crate::tree::TreeBuildContext::for_pid_with_deadline(pid, true, deadline)?
                    .child_context(crate::tree::element_bounds::ancestor_viewport(
                        &element,
                        request.deadline,
                    )?);
            Ok(ResolvedRoot {
                element,
                source,
                context,
                pid,
                process_instance: entry.process.process_instance.clone(),
                activation_eligible: false,
            })
        }
    }
}

fn verify_process(
    process: agent_desktop_core::ProcessId,
    instance: Option<&str>,
) -> Result<(), AdapterError> {
    let instance = instance.ok_or_else(|| {
        AdapterError::stale_ref_because("Live locator root has no process instance identity")
    })?;
    let pid = crate::system::process::process_identity::to_pid_t(process)?;
    match crate::system::process::process_identity::matches_instance(pid, instance) {
        Ok(true) => Ok(()),
        Ok(false) => Err(AdapterError::stale_ref_because(
            "Live locator root process instance is no longer running",
        )),
        Err(error) if error.code == ErrorCode::InvalidArgs => Err(AdapterError::stale_ref_because(
            "Live locator root has a malformed process instance identity",
        )),
        Err(error) => Err(error),
    }
}

fn resolve_window_surface(
    window: &agent_desktop_core::WindowInfo,
    surface: SnapshotSurface,
    deadline: std::time::Instant,
) -> Result<AXElement, AdapterError> {
    crate::tree::locator_deadline::remaining(deadline)?;
    let pid = crate::system::process::process_identity::to_pid_t(window.pid)?;
    let element = match surface {
        SnapshotSurface::Sheet | SnapshotSurface::Popover | SnapshotSurface::Alert => {
            crate::tree::window_surface::surface_for_window(window, surface, deadline)?.ok_or_else(
                || {
                    AdapterError::new(
                        ErrorCode::ElementNotFound,
                        format!("No open {} in window {}", surface.as_str(), window.id),
                    )
                },
            )?
        }
        SnapshotSurface::Window | SnapshotSurface::Dock if window.is_process_owner() => {
            crate::tree::properties::element::element_for_pid(pid)
        }
        SnapshotSurface::Window => {
            crate::system::window::window_resolve::window_element_for_info_with_deadline(
                window, deadline,
            )?
        }
        SnapshotSurface::Focused => focused_surface_of(window, pid, deadline)?,
        SnapshotSurface::Menu => crate::tree::app_menu::require_root(
            crate::tree::app_menu::root_for_pid(pid, SnapshotSurface::Menu, deadline),
            SnapshotSurface::Menu,
            "No open context menu",
        )?,
        SnapshotSurface::Menubar => crate::tree::app_menu::require_root(
            crate::tree::app_menu::root_for_pid(pid, SnapshotSurface::Menubar, deadline),
            SnapshotSurface::Menubar,
            "No menu bar found",
        )?,
        SnapshotSurface::MenuBarExtras => {
            crate::tree::shell_surface::extras_menu_bar(pid, deadline)?
                .ok_or_else(|| AdapterError::element_not_found("No menu bar extras found"))?
        }
        _ => return Err(AdapterError::not_supported("snapshot surface")),
    };
    crate::tree::locator_deadline::remaining(deadline)?;
    Ok(element)
}

#[cfg(test)]
#[path = "process_owner_tests.rs"]
mod process_owner_tests;
#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
