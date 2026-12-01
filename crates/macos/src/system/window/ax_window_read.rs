use agent_desktop_core::{AdapterError, AppInfo, ErrorCode, WindowInfo, WindowState};
use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::system::process::process_identity::{matches_instance, to_pid_t};
use crate::system::window::{window_ax_attributes, window_resolve};
use crate::tree::{AXElement, element_for_pid, properties::ax_ipc, surface_read};

pub(crate) fn list(app: &AppInfo, deadline: Instant) -> Result<Vec<WindowInfo>, AdapterError> {
    let pid = to_pid_t(app.pid)?;
    let instance = app
        .process_instance
        .as_deref()
        .ok_or_else(process_changed)?;
    if !matches_instance(pid, instance)? {
        return Err(process_changed());
    }
    let mut seen = HashSet::new();
    let windows = numbered_windows(pid, deadline)?;
    for (number, window) in &windows {
        if !seen.insert(*number) || ax_ipc::pid(window, deadline).ok() != Some(pid) {
            return Err(unverified_window());
        }
    }
    let application = element_for_pid(pid);
    let focus_deadline = deadline.min(Instant::now() + Duration::from_millis(50));
    let focused = surface_read::element(&application, "AXFocusedWindow", focus_deadline)
        .ok()
        .flatten()
        .and_then(|window| {
            window_resolve::ax_window_id_with_deadline(&window, focus_deadline)
                .ok()
                .flatten()
        });
    let result = windows
        .into_iter()
        .map(|(number, window)| {
            let attempt = deadline.min(Instant::now() + Duration::from_millis(50));
            let (title, minimized) =
                window_ax_attributes::read_title_and_minimized(&window, attempt)
                    .unwrap_or_default();
            WindowInfo {
                id: format!("w-{number}"),
                title: title.unwrap_or_default(),
                app: app.name.clone(),
                pid: app.pid,
                process_instance: Some(instance.to_owned()),
                bounds: None,
                state: WindowState {
                    is_focused: focused == Some(number),
                    accessible: true,
                    minimized,
                    visible: None,
                },
            }
        })
        .collect();
    if !matches_instance(pid, instance)? {
        return Err(process_changed());
    }
    surface_read::ensure_before_deadline(deadline)?;
    Ok(result)
}

pub(in crate::system::window) fn numbered_windows(
    pid: i32,
    deadline: Instant,
) -> Result<Vec<(i64, AXElement)>, AdapterError> {
    let application = element_for_pid(pid);
    let mut numbered = Vec::new();
    for window in surface_read::elements(&application, "AXWindows", deadline)? {
        let attempt = deadline.min(Instant::now() + Duration::from_millis(100));
        if let Some(number) = window_resolve::ax_window_id_with_deadline(&window, attempt)?
            && number > 0
        {
            numbered.push((number, window));
        }
    }
    surface_read::ensure_before_deadline(deadline)?;
    Ok(numbered)
}

fn unverified_window() -> AdapterError {
    AdapterError::timeout("AX window inventory could not verify a unique window identity")
        .with_details(serde_json::json!({ "retryable": true }))
}

fn process_changed() -> AdapterError {
    AdapterError::new(
        ErrorCode::Timeout,
        "Application identity could not be verified during the AX window read",
    )
    .with_details(serde_json::json!({ "retryable": true }))
}
