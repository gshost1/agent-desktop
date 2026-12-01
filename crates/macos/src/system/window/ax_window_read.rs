use agent_desktop_core::adapter::accessibility_window::AccessibilityWindow;
use agent_desktop_core::{AdapterError, AppInfo, WindowInfo, WindowState};
use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::system::process::process_identity::{matches_instance, to_pid_t};
use crate::system::window::{window_ax_attributes, window_resolve};
use crate::tree::{AXElement, element_for_pid, properties::ax_ipc, surface_read};

const WINDOW_METADATA_ATTEMPT: Duration = Duration::from_millis(50);

trait AxWindows {
    type Element;

    fn instance_is_current(&self, pid: i32, instance: &str) -> Result<bool, AdapterError>;
    fn windows(&self, pid: i32, deadline: Instant) -> Result<Vec<Self::Element>, AdapterError>;
    fn number(
        &self,
        window: &Self::Element,
        deadline: Instant,
    ) -> Result<Option<i64>, AdapterError>;
    fn pid(&self, window: &Self::Element, deadline: Instant) -> Option<i32>;
    fn focused_number(&self, pid: i32, deadline: Instant) -> Option<i64>;
    fn is_main(&self, window: &Self::Element, deadline: Instant) -> bool;
    fn surface_kind(&self, window: &Self::Element, deadline: Instant) -> Option<&'static str>;
    fn title_and_minimized(
        &self,
        window: &Self::Element,
        deadline: Instant,
    ) -> (Option<String>, Option<bool>);
}

struct LiveAxWindows;

impl AxWindows for LiveAxWindows {
    type Element = AXElement;

    fn instance_is_current(&self, pid: i32, instance: &str) -> Result<bool, AdapterError> {
        matches_instance(pid, instance)
    }

    fn windows(&self, pid: i32, deadline: Instant) -> Result<Vec<AXElement>, AdapterError> {
        surface_read::elements(&element_for_pid(pid), "AXWindows", deadline)
    }

    fn number(&self, window: &AXElement, deadline: Instant) -> Result<Option<i64>, AdapterError> {
        window_resolve::ax_window_id_with_deadline(window, deadline)
    }

    fn pid(&self, window: &AXElement, deadline: Instant) -> Option<i32> {
        ax_ipc::pid(window, deadline).ok()
    }

    fn focused_number(&self, pid: i32, deadline: Instant) -> Option<i64> {
        let window = surface_read::element(&element_for_pid(pid), "AXFocusedWindow", deadline)
            .ok()
            .flatten()?;
        self.number(&window, deadline).ok().flatten()
    }

    fn is_main(&self, window: &AXElement, deadline: Instant) -> bool {
        surface_read::boolean(window, "AXMain", deadline)
            .ok()
            .flatten()
            == Some(true)
    }

    fn surface_kind(&self, window: &AXElement, deadline: Instant) -> Option<&'static str> {
        let role = surface_read::string(window, "AXRole", deadline).ok()?;
        let subrole = surface_read::string(window, "AXSubrole", deadline).ok()?;
        known_window_kind(role.as_deref(), subrole.as_deref())
    }

    fn title_and_minimized(
        &self,
        window: &AXElement,
        deadline: Instant,
    ) -> (Option<String>, Option<bool>) {
        window_ax_attributes::read_title_and_minimized(window, deadline).unwrap_or_default()
    }
}

fn known_window_kind(role: Option<&str>, subrole: Option<&str>) -> Option<&'static str> {
    crate::tree::surface_inventory::engine_window_kind(role, subrole).or(role.map(|_| "window"))
}

pub(crate) fn list(
    app: &AppInfo,
    deadline: Instant,
) -> Result<Vec<AccessibilityWindow>, AdapterError> {
    list_with(&LiveAxWindows, app, deadline)
}

fn list_with<S: AxWindows>(
    source: &S,
    app: &AppInfo,
    deadline: Instant,
) -> Result<Vec<AccessibilityWindow>, AdapterError> {
    let pid = to_pid_t(app.pid)?;
    let instance = app
        .process_instance
        .as_deref()
        .ok_or_else(process_changed)?;
    if !source.instance_is_current(pid, instance)? {
        return Err(process_changed());
    }
    let mut seen = HashSet::new();
    let windows = read_numbers(source, pid, deadline)?;
    for (number, window) in &windows {
        if !seen.insert(*number) || source.pid(window, deadline) != Some(pid) {
            return Err(unverified_window());
        }
    }
    let focused = preferred_number(source, pid, &windows, deadline);
    let result = windows
        .into_iter()
        .map(|(number, window)| {
            let title_deadline = deadline.min(Instant::now() + WINDOW_METADATA_ATTEMPT);
            let (title, minimized) = source.title_and_minimized(&window, title_deadline);
            let kind_deadline = deadline.min(Instant::now() + WINDOW_METADATA_ATTEMPT);
            let surface_kind = source
                .surface_kind(&window, kind_deadline)
                .map(str::to_owned);
            let info = WindowInfo {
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
            };
            AccessibilityWindow { info, surface_kind }
        })
        .collect();
    if !source.instance_is_current(pid, instance)? {
        return Err(process_changed());
    }
    surface_read::ensure_before_deadline(deadline)?;
    Ok(result)
}

fn preferred_number<S: AxWindows>(
    source: &S,
    pid: i32,
    windows: &[(i64, S::Element)],
    deadline: Instant,
) -> Option<i64> {
    if windows.is_empty() {
        return None;
    }
    let now = Instant::now();
    let budget = Duration::from_millis(250).min(deadline.saturating_duration_since(now) / 4);
    let focus_deadline = now + budget - budget / 4;
    if let Some(focused) = source.focused_number(pid, focus_deadline)
        && windows.iter().any(|(number, _)| *number == focused)
    {
        return Some(focused);
    }
    let main_deadline = now + budget;
    for (index, (number, window)) in windows.iter().enumerate() {
        let now = Instant::now();
        let remaining = main_deadline.saturating_duration_since(now);
        let share = u32::try_from(windows.len() - index).unwrap_or(u32::MAX);
        if source.is_main(window, now + remaining / share) {
            return Some(*number);
        }
    }
    None
}

pub(in crate::system::window) fn numbered_windows(
    pid: i32,
    deadline: Instant,
) -> Result<Vec<(i64, AXElement)>, AdapterError> {
    read_numbers(&LiveAxWindows, pid, deadline)
}

fn read_numbers<S: AxWindows>(
    source: &S,
    pid: i32,
    deadline: Instant,
) -> Result<Vec<(i64, S::Element)>, AdapterError> {
    let mut numbered = Vec::new();
    for window in source.windows(pid, deadline)? {
        let attempt = deadline.min(Instant::now() + Duration::from_millis(100));
        if let Ok(Some(number)) = source.number(&window, attempt)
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
    AdapterError::timeout("Application identity could not be verified during the AX window read")
        .with_details(serde_json::json!({ "retryable": true }))
}

#[cfg(test)]
#[path = "ax_window_read_tests.rs"]
mod tests;
