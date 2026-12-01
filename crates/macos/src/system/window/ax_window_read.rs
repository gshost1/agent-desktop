use agent_desktop_core::{AdapterError, AppInfo, ErrorCode, WindowInfo, WindowState};
use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::system::process::process_identity::{matches_instance, to_pid_t};
use crate::system::window::{window_ax_attributes, window_resolve};
use crate::tree::{element_for_pid, properties::ax_ipc, surface_read};

pub(crate) fn list(app: &AppInfo, deadline: Instant) -> Result<Vec<WindowInfo>, AdapterError> {
    let pid = to_pid_t(app.pid)?;
    let instance = app
        .process_instance
        .as_deref()
        .ok_or_else(process_changed)?;
    if !matches_instance(pid, instance)? {
        return Err(process_changed());
    }
    let application = element_for_pid(pid);
    let mut seen = HashSet::new();
    let mut windows = Vec::new();
    for window in surface_read::elements(&application, "AXWindows", deadline)? {
        if Instant::now() >= deadline {
            break;
        }
        let attempt = deadline.min(Instant::now() + Duration::from_millis(100));
        if ax_ipc::pid(&window, attempt).ok() != Some(pid) {
            continue;
        }
        if let Ok(Some(number)) = window_resolve::ax_window_id_with_deadline(&window, attempt)
            && number > 0
            && seen.insert(number)
        {
            windows.push((number, window));
        }
    }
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
                    is_focused: false,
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
    Ok(result)
}

fn process_changed() -> AdapterError {
    AdapterError::new(
        ErrorCode::AppNotFound,
        "Application changed during the AX window read",
    )
}
