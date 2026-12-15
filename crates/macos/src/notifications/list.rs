use agent_desktop_core::{
    AdapterError, Deadline, InteractionPolicy, NotificationFilter, NotificationInfo,
};

use crate::MacOSAdapter;

use super::nc_session::{NcSession, close_session};

pub fn list_notifications(
    adapter: &MacOSAdapter,
    filter: &NotificationFilter,
    policy: InteractionPolicy,
    deadline: Deadline,
) -> Result<Vec<NotificationInfo>, AdapterError> {
    list_with_session(
        adapter,
        || NcSession::open(policy, deadline),
        |session| {
            let result = list_from_nc(filter, session.pid(), deadline);
            close_session(session, result)
        },
    )
}

pub(super) fn list_with_session<T>(
    adapter: &MacOSAdapter,
    open: impl FnOnce() -> Result<NcSession, AdapterError>,
    read_and_close: impl FnOnce(NcSession) -> Result<T, AdapterError>,
) -> Result<T, AdapterError> {
    adapter.tag_synthetic_events(|| open().and_then(read_and_close))
}

fn list_from_nc(
    filter: &NotificationFilter,
    pid: i32,
    deadline: Deadline,
) -> Result<Vec<NotificationInfo>, AdapterError> {
    let entries = list_entries(filter, pid, deadline)?;
    Ok(entries.into_iter().map(|e| e.info).collect())
}

pub(super) struct NotificationEntry {
    pub info: NotificationInfo,
    pub element: crate::tree::AXElement,
}

pub(super) fn list_entries(
    filter: &NotificationFilter,
    pid: i32,
    deadline: Deadline,
) -> Result<Vec<NotificationEntry>, AdapterError> {
    use crate::tree::element_for_pid;

    let app = element_for_pid(pid);
    let windows = crate::notifications::read::children_for_attribute(&app, "AXWindows", deadline)?;
    if windows.is_empty() {
        return Ok(vec![]);
    }

    let mut scan = super::scan::NotificationScan::new(filter, deadline);
    for window in &windows {
        let top_children = crate::notifications::read::children(window, deadline)?;
        scan.collect(&top_children, 0)?;
        if scan.is_full() {
            break;
        }
    }
    Ok(scan.finish())
}
