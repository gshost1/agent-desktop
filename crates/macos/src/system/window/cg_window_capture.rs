use agent_desktop_core::{AdapterError, AppInfo, Rect, WindowInfo};
use core_graphics::window::{kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly};
use std::time::{Instant, SystemTime};

use super::{
    WindowDictionary, WindowRecord, WindowRecordScope,
    cache_scope::CacheScope,
    records_from_dictionaries, window_dictionaries_with_deadline, window_list_options,
    worker::{CG_CALL_CAP, worker},
};

pub(in crate::system) fn warm() {
    let _ = all(Instant::now() + CG_CALL_CAP, |_| Ok(()));
}

pub(crate) fn cached_windows(app: &AppInfo) -> Result<Vec<WindowInfo>, AdapterError> {
    let pid = crate::system::process::process_identity::to_pid_t(app.pid)?;
    let Some(instance) = app.process_instance.as_deref() else {
        return Ok(Vec::new());
    };
    worker()?
        .cached(pid, instance)
        .into_iter()
        .map(|record| record.into_window_info(false, None, false))
        .collect()
}

pub(in crate::system) fn largest_onscreen(pid: i32) -> Result<Option<Rect>, AdapterError> {
    onscreen(Instant::now() + CG_CALL_CAP, move |windows| {
        Ok(windows
            .iter()
            .filter(|window| {
                super::int_field(window, "kCGWindowOwnerPID") == Some(i64::from(pid))
                    && super::int_field(window, "kCGWindowLayer") == Some(0)
            })
            .filter_map(|window| super::rect_field(window, "kCGWindowBounds"))
            .filter(|bounds| bounds.width > 0.0 && bounds.height > 0.0)
            .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height))))
    })
}

pub(in crate::system) fn capture_records(
    deadline: Instant,
    scope: WindowRecordScope<'_>,
) -> Result<Vec<WindowRecord>, AdapterError> {
    let pids = match scope {
        WindowRecordScope::Pids(pids) => Some(pids.clone()),
        _ => None,
    };
    let exact = match scope {
        WindowRecordScope::Pid(pid) => WindowRecordScope::Pid(pid),
        WindowRecordScope::Window(number) => WindowRecordScope::Window(number),
        _ => WindowRecordScope::All,
    };
    all(deadline, move |dictionaries| {
        let scope = pids.as_ref().map_or(exact, WindowRecordScope::Pids);
        records_from_dictionaries(dictionaries, scope)
    })
}

pub(in crate::system) fn all<T: Send + 'static>(
    deadline: Instant,
    decode: impl FnOnce(Vec<WindowDictionary>) -> Result<T, AdapterError> + Send + 'static,
) -> Result<T, AdapterError> {
    capture(deadline, window_list_options(), CacheScope::All, decode)
}

pub(in crate::system) fn onscreen<T: Send + 'static>(
    deadline: Instant,
    decode: impl FnOnce(Vec<WindowDictionary>) -> Result<T, AdapterError> + Send + 'static,
) -> Result<T, AdapterError> {
    capture(
        deadline,
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        CacheScope::Onscreen,
        decode,
    )
}

fn capture<T: Send + 'static>(
    deadline: Instant,
    options: core_graphics::window::CGWindowListOption,
    scope: CacheScope,
    decode: impl FnOnce(Vec<WindowDictionary>) -> Result<T, AdapterError> + Send + 'static,
) -> Result<T, AdapterError> {
    worker()?.capture(
        deadline,
        move || {
            let sampled = SystemTime::now();
            let dictionaries = window_dictionaries_with_deadline(options, deadline)?;
            let result = decode(dictionaries.clone());
            Ok((result, move || {
                records_from_dictionaries(dictionaries, WindowRecordScope::All)
                    .ok()
                    .map(|records| cache_records(records, sampled))
            }))
        },
        scope,
    )?
}

pub(in crate::system::window) fn cache_records(
    mut records: Vec<WindowRecord>,
    sampled: SystemTime,
) -> Vec<WindowRecord> {
    use crate::system::process::process_identity::ProcessIdentity;

    let mut instances = std::collections::HashMap::new();
    records.retain_mut(|record| {
        record.process_instance = instances
            .entry(record.pid)
            .or_insert_with(|| {
                ProcessIdentity::capture(record.pid)
                    .ok()
                    .flatten()
                    .filter(|identity| identity.started_by(sampled))
                    .map(ProcessIdentity::token)
            })
            .clone();
        record.window_number > 0 && record.process_instance.is_some()
    });
    records
}

#[cfg(test)]
#[path = "cg_window_capture_tests.rs"]
mod tests;
