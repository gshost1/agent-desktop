use agent_desktop_core::{
    AdapterError, ErrorCode, Rect, WINDOW_INVENTORY_TIMEOUT_KIND, WindowInfo,
};
use core_foundation::{base::CFType, dictionary::CFDictionary, string::CFString};
use std::time::Instant;

use crate::system::window::window_presence::WindowPresence;

#[path = "cg_window_capture.rs"]
pub(super) mod capture;
#[path = "cg_window_worker.rs"]
pub(super) mod worker;

pub(in crate::system) type WindowDictionary = CFDictionary<CFString, CFType>;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WindowRecord {
    pub(crate) app_name: String,
    pub(crate) pid: i32,
    pub(crate) title: Option<String>,
    pub(crate) window_number: i64,
    pub(crate) bounds: Rect,
    pub(crate) presence: WindowPresence,
    pub(crate) process_instance: Option<String>,
}

impl WindowRecord {
    /// A record whose title is still unknown becomes an empty title, the
    /// cross-platform form of an unknown title. The owner's name is never a
    /// window title.
    pub(crate) fn into_window_info(
        self,
        is_focused: bool,
        minimized: Option<bool>,
        accessible: bool,
    ) -> Result<WindowInfo, AdapterError> {
        Ok(WindowInfo {
            id: format!("w-{}", self.window_number),
            title: self.title.unwrap_or_default(),
            app: self.app_name,
            pid: crate::system::process::process_identity::from_pid_t(self.pid)?,
            process_instance: self.process_instance,
            bounds: Some(self.bounds),
            state: agent_desktop_core::WindowState {
                is_focused,
                accessible,
                minimized,
                visible: Some(self.presence.is_onscreen()),
            },
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum WindowRecordScope<'a> {
    Pid(i32),
    Pids(&'a rustc_hash::FxHashSet<i32>),
    Window(i64),
    All,
}

impl WindowRecordScope<'_> {
    fn matches(self, pid: i32, window_number: i64) -> bool {
        match self {
            Self::Pid(expected) => pid == expected,
            Self::Pids(expected) => expected.contains(&pid),
            Self::Window(expected) => window_number == expected,
            Self::All => true,
        }
    }
}

pub(crate) fn window_records_until(
    deadline: Instant,
    scope: WindowRecordScope<'_>,
) -> Result<Vec<WindowRecord>, AdapterError> {
    match scope {
        WindowRecordScope::Pid(pid) => {
            crate::system::connection_warmup::start_applications(&[pid], deadline)
        }
        WindowRecordScope::Pids(pids) => crate::system::connection_warmup::start_applications(
            &pids.iter().copied().collect::<Vec<_>>(),
            deadline,
        ),
        WindowRecordScope::Window(_) | WindowRecordScope::All => {}
    }
    let mut records = stabilize_records_until(deadline, || capture_once(deadline, scope))?;
    super::window_presence::retain_published_floating(&mut records, |pid| {
        super::window_presence::published_windows(pid, deadline)
    });
    Ok(records)
}

fn capture_once(
    deadline: Instant,
    scope: WindowRecordScope<'_>,
) -> Result<Vec<WindowRecord>, AdapterError> {
    ensure_before_deadline(deadline)?;
    let mut records = capture::capture_records(deadline, scope)?;
    capture_process_instances(&mut records, deadline)?;
    ensure_before_deadline(deadline)?;
    Ok(records)
}

fn stabilize_records_until(
    deadline: Instant,
    mut capture: impl FnMut() -> Result<Vec<WindowRecord>, AdapterError>,
) -> Result<Vec<WindowRecord>, AdapterError> {
    let mut previous: Option<Vec<WindowRecord>> = None;
    let mut attempts = 0_u64;
    let mut churn_events = 0_u64;
    let mut last_failure: Option<AdapterError> = None;
    loop {
        if Instant::now() >= deadline {
            return Err(expired_deadline_error(
                attempts,
                churn_events,
                last_failure.as_ref(),
            ));
        }
        attempts += 1;
        match capture() {
            Ok(current) => {
                if previous.as_ref().is_some_and(|prior| {
                    super::cg_window_signature::inventory_signature(prior)
                        == super::cg_window_signature::inventory_signature(&current)
                }) {
                    return Ok(current);
                }
                churn_events += u64::from(previous.is_some());
                previous = Some(current);
                last_failure = None;
            }
            Err(error) if retryable_inventory_error(&error) => {
                previous = None;
                last_failure = Some(error);
            }
            Err(error) => return Err(error),
        }
        crate::system::inventory_recapture::pause_before_next_capture(
            attempts,
            last_failure.is_some(),
            deadline,
        );
    }
}

pub(in crate::system) fn records_from_dictionaries(
    dictionaries: Vec<WindowDictionary>,
    scope: WindowRecordScope<'_>,
) -> Result<Vec<WindowRecord>, AdapterError> {
    let mut records = Vec::new();
    for dictionary in dictionaries {
        let layer = required_int_field(&dictionary, "kCGWindowLayer")?;
        let Some(presence) =
            WindowPresence::classify(layer, || bool_field(&dictionary, "kCGWindowIsOnscreen"))?
        else {
            continue;
        };
        let pid = i32::try_from(required_int_field(&dictionary, "kCGWindowOwnerPID")?)
            .map_err(|_| invalid_field_error("kCGWindowOwnerPID"))?;
        if pid <= 0 {
            continue;
        }
        let window_number = required_int_field(&dictionary, "kCGWindowNumber")?;
        if !scope.matches(pid, window_number) {
            continue;
        }
        if dictionary
            .find(CFString::new("kCGWindowOwnerName"))
            .is_none()
        {
            continue;
        }
        let app_name = required_string_field(&dictionary, "kCGWindowOwnerName")?;
        if app_name.is_empty() {
            continue;
        }
        let bounds = rect_field(&dictionary, "kCGWindowBounds")
            .ok_or_else(|| missing_field_error("kCGWindowBounds"))?;
        records.push(WindowRecord {
            app_name,
            pid,
            title: string_field(&dictionary, "kCGWindowName").filter(|title| !title.is_empty()),
            window_number,
            bounds,
            presence,
            process_instance: None,
        });
    }
    Ok(records)
}

pub(in crate::system) fn window_dictionaries() -> Result<Vec<WindowDictionary>, AdapterError> {
    window_dictionaries_with_deadline(None)
}

fn window_dictionaries_with_deadline(
    deadline: Option<Instant>,
) -> Result<Vec<WindowDictionary>, AdapterError> {
    use crate::tree::properties::cf_type::borrowed_cf_dictionary;
    use core_graphics::display::CGDisplay;
    let options = window_list_options();
    let array = {
        let _timing =
            deadline.map(|end| agent_desktop_core::EngineTiming::until("cg_window_list", end));
        CGDisplay::window_list_info(options, None)
    }
    .ok_or_else(|| {
        inventory_error("CGWindowListCopyWindowInfo returned null instead of a window inventory")
    })?;

    let values = array.get_all_values();
    let mut dictionaries = Vec::with_capacity(values.len());
    for raw in values {
        let dictionary = borrowed_cf_dictionary(raw as core_foundation::base::CFTypeRef)
            .ok_or_else(|| inventory_error("CoreGraphics returned a non-dictionary window"))?;
        dictionaries.push(dictionary);
    }
    Ok(dictionaries)
}

fn window_list_options() -> core_graphics::window::CGWindowListOption {
    core_graphics::window::kCGWindowListOptionAll
        | core_graphics::window::kCGWindowListExcludeDesktopElements
}

pub(in crate::system) fn capture_process_instances(
    records: &mut [WindowRecord],
    deadline: Instant,
) -> Result<(), AdapterError> {
    capture_process_instances_with(records, deadline, |pid| {
        crate::system::process::process_identity::token_for_pid(pid)
    })
}

fn capture_process_instances_with(
    records: &mut [WindowRecord],
    deadline: Instant,
    mut resolve: impl FnMut(i32) -> Result<Option<String>, AdapterError>,
) -> Result<(), AdapterError> {
    let mut instances = std::collections::HashMap::<i32, String>::new();
    for record in records {
        ensure_before_deadline(deadline)?;
        let instance = match instances.entry(record.pid) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.get().clone(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let instance = resolve(record.pid)?
                    .ok_or_else(|| inventory_error("Window owner exited during inventory"))?;
                entry.insert(instance).clone()
            }
        };
        record.process_instance = Some(instance);
    }
    Ok(())
}

pub(in crate::system) fn ensure_before_deadline(deadline: Instant) -> Result<(), AdapterError> {
    if Instant::now() >= deadline {
        return Err(inventory_timeout("CoreGraphics window inventory timed out"));
    }
    Ok(())
}

fn inventory_timeout(message: &str) -> AdapterError {
    AdapterError::timeout(message).with_details(serde_json::json!({
        "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
    }))
}

pub(in crate::system) fn inventory_error(message: &str) -> AdapterError {
    AdapterError::new(ErrorCode::AppUnresponsive, message)
        .with_suggestion("Retry after WindowServer finishes updating the window inventory")
        .with_details(serde_json::json!({
            "kind": "inventory_source",
            "source": "core_graphics_windows",
            "retryable": true,
        }))
}

fn retryable_inventory_error(error: &AdapterError) -> bool {
    error.code == ErrorCode::AppUnresponsive && error.is_explicitly_retryable()
}

fn expired_deadline_error(
    attempts: u64,
    churn_events: u64,
    last_failure: Option<&AdapterError>,
) -> AdapterError {
    if attempts == 0 {
        return inventory_timeout(
            "CoreGraphics window inventory deadline elapsed before any capture attempt",
        );
    }
    unstable_inventory_error(attempts, churn_events, last_failure)
}

fn unstable_inventory_error(
    attempts: u64,
    churn_events: u64,
    last_failure: Option<&AdapterError>,
) -> AdapterError {
    let mut details = serde_json::json!({
        "kind": "core_graphics_window_inventory_unstable",
        "attempts": attempts,
        "churn_events": churn_events,
        "retryable": true,
    });
    if let Some(error) = last_failure {
        details["last_failure"] = serde_json::json!(error.message);
        if let Some(failure_details) = &error.details {
            details["last_failure_details"] = failure_details.clone();
        }
    }
    AdapterError::timeout("CoreGraphics window inventory did not stabilize before the deadline")
        .with_suggestion("Retry after active window animations and application launches settle")
        .with_details(details)
}

fn missing_field_error(field: &str) -> AdapterError {
    inventory_error(&format!(
        "CoreGraphics window inventory omitted required field {field}"
    ))
}

fn invalid_field_error(field: &str) -> AdapterError {
    inventory_error(&format!(
        "CoreGraphics window inventory returned invalid field {field}"
    ))
}

fn required_int_field(dict: &WindowDictionary, key: &str) -> Result<i64, AdapterError> {
    int_field(dict, key).ok_or_else(|| missing_field_error(key))
}

fn required_string_field(dict: &WindowDictionary, key: &str) -> Result<String, AdapterError> {
    string_field(dict, key).ok_or_else(|| missing_field_error(key))
}

pub(in crate::system) fn int_field(dict: &WindowDictionary, key: &str) -> Option<i64> {
    use crate::tree::properties::cf_type::borrowed_cf_number;
    use core_foundation::base::TCFType;

    let key = CFString::new(key);
    dict.find(&key)
        .and_then(|value| borrowed_cf_number(value.as_concrete_TypeRef()))
        .and_then(|number| number.to_i64())
}

fn string_field(dict: &WindowDictionary, key: &str) -> Option<String> {
    use crate::tree::properties::cf_type::borrowed_cf_string;
    use core_foundation::base::TCFType;

    let key = CFString::new(key);
    dict.find(&key)
        .and_then(|value| borrowed_cf_string(value.as_concrete_TypeRef()))
        .map(|value| value.to_string())
}

fn bool_field(dict: &WindowDictionary, key: &str) -> Result<bool, AdapterError> {
    use core_foundation::boolean::CFBoolean;

    let cf_key = CFString::new(key);
    let Some(value) = dict.find(&cf_key) else {
        return Ok(false);
    };
    value
        .downcast::<CFBoolean>()
        .map(bool::from)
        .ok_or_else(|| invalid_field_error(key))
}

pub(in crate::system) fn rect_field(dict: &WindowDictionary, key: &str) -> Option<Rect> {
    use crate::tree::properties::cf_type::borrowed_cf_dictionary;
    use core_foundation::base::TCFType;

    let bounds = dict
        .find(CFString::new(key))
        .and_then(|value| borrowed_cf_dictionary(value.as_concrete_TypeRef()))?;
    Some(Rect {
        x: int_or_float_field(&bounds, "X")?,
        y: int_or_float_field(&bounds, "Y")?,
        width: int_or_float_field(&bounds, "Width")?,
        height: int_or_float_field(&bounds, "Height")?,
    })
}

pub(in crate::system) fn int_or_float_field(dict: &WindowDictionary, key: &str) -> Option<f64> {
    use crate::tree::properties::cf_type::borrowed_cf_number;
    use core_foundation::base::TCFType;

    let key = CFString::new(key);
    dict.find(&key)
        .and_then(|value| borrowed_cf_number(value.as_concrete_TypeRef()))
        .and_then(|number| number.to_f64())
}

#[cfg(test)]
#[path = "cg_window_tests.rs"]
mod tests;
