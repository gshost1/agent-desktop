use agent_desktop_core::system::launch_notes::LaunchNotes;
use agent_desktop_core::{
    AdapterError, AppInfo, Deadline, DeliverySemantics, ErrorCode, WindowInfo,
    system::launch_options::LaunchOptions, system::launch_path::LaunchPath,
    system::launch_result::LaunchResult,
};
use std::time::{Duration, Instant};

use self::launch_settle::{SettleProbes, launch_target_gone, settle_window};
use self::launch_window::LaunchWindow;
use crate::system::launch_plan::{LaunchPlan, plan_launch};
use crate::system::launch_target::{launch_target, required_instance, validate_launched_target};
use crate::system::window::cg_window::WindowRecord;

const MAX_ARGUMENT_COUNT: usize = 256;
const MAX_ENVIRONMENT_COUNT: usize = 256;
const MAX_LAUNCH_TEXT_BYTES: usize = 1024 * 1024;

pub(crate) fn launch_app_impl(
    id: &str,
    options: &LaunchOptions,
    parent_deadline: Deadline,
) -> Result<LaunchResult, AdapterError> {
    validate_app_identifier(id).map_err(before_launch)?;
    validate_launch_options(options).map_err(before_launch)?;
    let deadline = if options.timeout_ms == 0 {
        parent_deadline
    } else {
        parent_deadline.capped(Duration::from_millis(options.timeout_ms))
    };
    ensure_launch_budget(deadline, id).map_err(before_launch)?;
    let initial = matching_apps(id, deadline).map_err(before_launch)?;
    let plan = plan_launch(options, initial.len());
    let path = match plan {
        LaunchPlan::AttachRunning | LaunchPlan::ActivateRunning => {
            return use_running_app(&initial[0], plan, options, deadline);
        }
        LaunchPlan::LaunchServices(path) => path,
    };
    let target = launch_target(options, initial).map_err(before_launch)?;

    let launched = crate::system::launch_workspace::open(id, options, deadline)?;
    validate_launched_target(&target, &launched).map_err(after_launch)?;
    if options.presentation.activate {
        let pid = agent_desktop_core::ProcessId::try_from(launched.0)
            .map_err(|_| AdapterError::internal("Launched process identifier is out of range"))?;
        let process = agent_desktop_core::ProcessIdentity::new(pid, launched.1.clone());
        crate::system::focus::focus_process(&process, deadline).map_err(after_launch)?;
    }
    let window =
        settled_window(launched.0, &launched.1, options, deadline).map_err(after_launch)?;
    let off_space = launch_off_space::process_windows(launched.0, deadline);
    result_from_launched(&launched, window, id, path, off_space).map_err(after_launch)
}

/// A running application is reported, and brought forward when asked, without
/// Launch Services. Launch Services answers a running application with a
/// reopen event, and an application with no window responds to that by opening
/// one the caller never asked for. Activation reads whatever windows already
/// exist: it creates none.
fn use_running_app(
    app: &AppInfo,
    plan: LaunchPlan,
    options: &LaunchOptions,
    deadline: Deadline,
) -> Result<LaunchResult, AdapterError> {
    let activates = plan == LaunchPlan::ActivateRunning;
    let instance = required_instance(app).map_err(before_launch)?;
    let pid = super::process::process_identity::to_pid_t(app.pid).map_err(before_launch)?;
    if activates {
        activate_running(pid, &instance, deadline)?;
    }
    let (window, several) = exact_window(pid, &instance, deadline)
        .map_err(|error| {
            if activates {
                after_launch(error)
            } else {
                before_launch(error)
            }
        })?
        .into_parts();
    let path = if activates {
        LaunchPath::ActivatedRunning
    } else {
        LaunchPath::AttachedRunning
    };
    let notes = joined_notes([several, ignored_inputs_hint(options)]);
    let off_space = launch_off_space::process_windows(pid, deadline);
    Ok(result_from_app(app, (window, notes), path, off_space))
}

fn activate_running(pid: i32, instance: &str, deadline: Deadline) -> Result<(), AdapterError> {
    if !super::process::process_identity::matches_instance(pid, instance).map_err(before_launch)? {
        return Err(AdapterError::new(
            ErrorCode::AppUnresponsive,
            "Application process instance changed before activation",
        )
        .with_details(serde_json::json!({ "pid": pid, "complete": false }))
        .with_disposition(DeliverySemantics::not_delivered()));
    }
    let pid = agent_desktop_core::ProcessId::try_from(pid)
        .map_err(|_| AdapterError::internal("Running process identifier is out of range"))?;
    let process = agent_desktop_core::ProcessIdentity::new(pid, instance);
    crate::system::focus::focus_process(&process, deadline)
}

fn joined_notes(notes: [Option<String>; 2]) -> Option<String> {
    let notes: Vec<String> = notes.into_iter().flatten().collect();
    (!notes.is_empty()).then(|| notes.join(" "))
}

/// A running application receives no launch arguments or environment, because
/// they apply only to the process Launch Services starts. Saying so beats
/// dropping them without a word.
fn ignored_inputs_hint(options: &LaunchOptions) -> Option<String> {
    (!options.args.is_empty() || !options.env.is_empty()).then(|| {
        "--arg and --env apply only to a fresh process, and the app was already running, so \
         they were not delivered. Add --no-attach to start a new instance with them."
            .to_owned()
    })
}

/// Waits for the launch's window while the launched process lives. See
/// `settle_window` for when the wait ends.
fn settled_window(
    pid: i32,
    process_instance: &str,
    options: &LaunchOptions,
    deadline: Deadline,
) -> Result<LaunchWindow, AdapterError> {
    settle_window(
        SettleProbes {
            read: || exact_window(pid, process_instance, deadline),
            startup_finished: || startup_finished(pid, process_instance),
            alive: || ensure_launched_alive(pid, process_instance),
        },
        options,
        deadline,
    )
}

/// Whether the application reports that it finished starting up. The window
/// server keeps no record of a process that exited, and none of one that has
/// not registered yet, so libproc decides which happened.
fn startup_finished(pid: i32, process_instance: &str) -> Result<bool, AdapterError> {
    use crate::system::appkit_bridge::StartupState;
    match crate::system::appkit_bridge::startup_state(pid) {
        StartupState::Starting => Ok(false),
        StartupState::Finished => Ok(true),
        StartupState::NoRecord => ensure_launched_alive(pid, process_instance).map(|()| true),
    }
}

/// `Err` once the launched process instance no longer runs.
fn ensure_launched_alive(pid: i32, process_instance: &str) -> Result<(), AdapterError> {
    if super::process::process_identity::matches_instance(pid, process_instance)? {
        Ok(())
    } else {
        Err(launch_target_gone(pid))
    }
}

/// The attaching path reports the display name, so the launching path has to
/// report the same thing for the same field. A window already carries it; the
/// requested identifier is the fallback when there is no window to ask.
fn launched_display_name(window: Option<&WindowInfo>, id: &str) -> String {
    window
        .map(|window| window.app.clone())
        .unwrap_or_else(|| id.to_owned())
}

/// The result of a launch that used a running application. A windowless result
/// with no other note explains an off-Space window from `off_space`.
fn result_from_app(
    app: &AppInfo,
    (window, suggestion): (Option<WindowInfo>, Option<String>),
    path: LaunchPath,
    off_space: impl FnOnce() -> Result<Vec<WindowRecord>, AdapterError>,
) -> LaunchResult {
    let renderer = super::process::process_identity::to_pid_t(app.pid)
        .ok()
        .and_then(crate::system::renderer_kind::detect_chromium);
    let mut result = LaunchResult {
        app: app.name.clone(),
        pid: app.pid,
        process_instance: app.process_instance.clone(),
        window,
        cdp: None,
        renderer,
        notes: LaunchNotes {
            suggestion,
            launch_path: Some(path),
        },
    };
    launch_off_space::explain_off_space(&mut result, off_space);
    result
}

/// The result of a fresh launch. A windowless result with no other note
/// explains an off-Space window from `off_space`.
fn result_from_launched(
    launched: &(i32, String),
    window: LaunchWindow,
    id: &str,
    path: LaunchPath,
    off_space: impl FnOnce() -> Result<Vec<WindowRecord>, AdapterError>,
) -> Result<LaunchResult, AdapterError> {
    let renderer = crate::system::renderer_kind::detect_chromium(launched.0);
    let (window, several) = window.into_parts();
    let mut result = LaunchResult {
        app: launched_display_name(window.as_ref(), id),
        pid: agent_desktop_core::ProcessId::try_from(launched.0)
            .map_err(|_| AdapterError::internal("Launched process identifier is out of range"))?,
        process_instance: Some(launched.1.clone()),
        window,
        cdp: None,
        renderer,
        notes: LaunchNotes {
            suggestion: several,
            launch_path: Some(path),
        },
    };
    launch_off_space::explain_off_space(&mut result, off_space);
    Ok(result)
}

fn matching_apps(id: &str, deadline: Deadline) -> Result<Vec<AppInfo>, AdapterError> {
    ensure_launch_budget(deadline, id)?;
    let until = deadline_instant(deadline)?;
    crate::system::app::app_inventory::stabilize_apps_until(until, || {
        let inventory = super::app::workspace_scoped_apps::list_apps_scoped_until(id, None, until)?;
        if inventory.apps.is_empty() {
            super::app::workspace_apps::require_complete_for_launch(&inventory.skipped)?;
        }
        Ok(inventory.apps)
    })
}

fn exact_window(
    pid: i32,
    process_instance: &str,
    deadline: Deadline,
) -> Result<LaunchWindow, AdapterError> {
    let windows = crate::system::window::window_inventory::real_windows_for_pid_until(
        pid,
        deadline_instant(deadline)?,
    )?;
    if windows
        .iter()
        .any(|window| window.process_instance.as_deref() != Some(process_instance))
    {
        return Err(AdapterError::new(
            ErrorCode::AppUnresponsive,
            "Application process instance changed while waiting for its window",
        )
        .with_details(serde_json::json!({ "pid": pid, "complete": false })));
    }
    Ok(LaunchWindow::pick(windows))
}

fn ensure_launch_budget(deadline: Deadline, id: &str) -> Result<(), AdapterError> {
    if deadline.is_expired() {
        return Err(deadline
            .timeout_error()
            .with_details(serde_json::json!({ "app_name": id })));
    }
    Ok(())
}

fn before_launch(error: AdapterError) -> AdapterError {
    error.with_disposition(DeliverySemantics::not_delivered())
}

fn validate_app_identifier(id: &str) -> Result<(), AdapterError> {
    let safe_bundle_id = !looks_like_bundle_id(id)
        || id.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        });
    if id.is_empty()
        || id.contains("..")
        || id.contains('/')
        || id.chars().any(char::is_control)
        || !safe_bundle_id
    {
        return Err(AdapterError::new(
            ErrorCode::InvalidArgs,
            "Invalid app identifier: use a bare app name or bundle identifier",
        )
        .with_details(serde_json::json!({ "app_name": id }))
        .with_suggestion("Use an app name like 'Safari' or bundle ID like 'com.apple.Safari'."));
    }
    Ok(())
}

fn validate_launch_options(options: &LaunchOptions) -> Result<(), AdapterError> {
    if options.cwd.is_some() {
        return Err(AdapterError::new(
            ErrorCode::ActionNotSupported,
            "macOS Launch Services does not support an exact launch working directory",
        )
        .with_suggestion("Remove --cwd, or start the app through a dedicated launcher script"));
    }
    if options.presentation.reopen && !options.attach_if_running {
        return Err(AdapterError::new(
            ErrorCode::InvalidArgs,
            "A reopen applies to the running instance and cannot start a new instance",
        )
        .with_suggestion("Remove --reopen or --no-attach."));
    }
    if options.args.len() > MAX_ARGUMENT_COUNT || options.env.len() > MAX_ENVIRONMENT_COUNT {
        return Err(AdapterError::new(
            ErrorCode::InvalidArgs,
            "Launch argument or environment entry count exceeds the supported limit",
        ));
    }
    let text_bytes = options
        .args
        .iter()
        .map(String::len)
        .chain(
            options
                .env
                .iter()
                .map(|(key, value)| key.len() + value.len()),
        )
        .try_fold(0_usize, usize::checked_add)
        .ok_or_else(|| AdapterError::new(ErrorCode::InvalidArgs, "Launch options are too large"))?;
    if text_bytes > MAX_LAUNCH_TEXT_BYTES {
        return Err(AdapterError::new(
            ErrorCode::InvalidArgs,
            "Launch argument and environment data exceeds one MiB",
        ));
    }
    Ok(())
}

pub(crate) fn looks_like_bundle_id(id: &str) -> bool {
    id.contains('.') && !id.ends_with(".app") && !id.contains(' ')
}

fn after_launch(error: AdapterError) -> AdapterError {
    error.with_disposition(DeliverySemantics::delivered_unverified())
}

fn deadline_instant(deadline: Deadline) -> Result<Instant, AdapterError> {
    Instant::now()
        .checked_add(deadline.remaining())
        .ok_or_else(|| AdapterError::new(ErrorCode::InvalidArgs, "Launch deadline is out of range"))
}

#[cfg(test)]
#[path = "launch_tests.rs"]
mod tests;

#[path = "launch_settle.rs"]
pub(crate) mod launch_settle;

#[path = "launch_window.rs"]
pub(crate) mod launch_window;

#[path = "launch_off_space.rs"]
pub(crate) mod launch_off_space;
