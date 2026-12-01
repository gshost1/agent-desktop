use agent_desktop_core::AdapterError;
use std::time::Instant;

use super::{
    WindowRecord, WindowRecordScope, records_from_dictionaries, window_dictionaries_with_deadline,
    worker::worker,
};

pub(super) fn capture_records(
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
    worker()?.capture(
        deadline,
        move || {
            let dictionaries = window_dictionaries_with_deadline(Some(deadline))?;
            let scope = pids.as_ref().map_or(exact, WindowRecordScope::Pids);
            let records = records_from_dictionaries(dictionaries.clone(), scope);
            let cached = records_from_dictionaries(dictionaries, WindowRecordScope::All)
                .ok()
                .map(cache_records);
            Ok((records, cached))
        },
        None,
    )?
}

pub(in crate::system::window) fn cache_records(
    mut records: Vec<WindowRecord>,
) -> Vec<WindowRecord> {
    use crate::system::process::process_identity::token_for_pid;

    let mut instances = std::collections::HashMap::new();
    records.retain_mut(|record| {
        record.process_instance = instances
            .entry(record.pid)
            .or_insert_with(|| token_for_pid(record.pid).ok().flatten())
            .clone();
        record.window_number > 0 && record.process_instance.is_some()
    });
    records
}
