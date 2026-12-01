use super::state_lock;
use crate::{AppId, Deadline, PlatformAdapter, ProcessId};
use std::fs;
use std::path::Path;
use std::time::SystemTime;

const MAX_APP_FOLDERS: usize = 64;

pub(super) fn remove_old_instances(
    adapter: &dyn PlatformAdapter,
    directory: &Path,
    current: &AppId,
    deadline: Deadline,
) {
    if !fs::symlink_metadata(directory).is_ok_and(|metadata| metadata.is_dir()) {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut retained = 1;
    let mut by_age = Vec::new();
    for entry in entries {
        if deadline.is_expired() {
            return;
        }
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        let Some((pid, started)) = name.to_str().and_then(parse_instance) else {
            continue;
        };
        if (pid == current.pid && started == current.started_ms)
            || !entry.file_type().is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        let Ok(process) = ProcessId::try_from(pid) else {
            continue;
        };
        let path = entry.path();
        match adapter.process_started_ms(process, deadline) {
            Ok(actual) if actual == Some(started) => {
                if let Some(modified) = state_mtime(&path) {
                    by_age.push((modified, path));
                }
            }
            Ok(_) if remove_if_unlocked(directory, &path, None, deadline) => continue,
            _ => {}
        }
        retained += 1;
    }
    if retained <= MAX_APP_FOLDERS || deadline.is_expired() {
        return;
    }
    by_age.sort_unstable();
    for (modified, path) in by_age {
        if retained <= MAX_APP_FOLDERS || deadline.is_expired() {
            break;
        }
        if remove_if_unlocked(directory, &path, Some(modified), deadline) {
            retained -= 1;
        }
    }
}

fn state_mtime(directory: &Path) -> Option<SystemTime> {
    let metadata = fs::symlink_metadata(directory.join("state.json")).ok()?;
    if !metadata.is_file() {
        return None;
    }
    metadata.modified().ok()
}

fn parse_instance(name: &str) -> Option<(i32, u64)> {
    let (pid, started) = name.split_once('-')?;
    let pid: i32 = pid.parse().ok()?;
    let started: u64 = started.parse().ok()?;
    (pid > 0 && name == format!("{pid}-{started}")).then_some((pid, started))
}

fn remove_if_unlocked(
    root: &Path,
    directory: &Path,
    expected_mtime: Option<SystemTime>,
    deadline: Deadline,
) -> bool {
    if deadline.is_expired() {
        return false;
    }
    let Some(_gate) = state_lock::try_prune_lock(root) else {
        return false;
    };
    if !fs::symlink_metadata(directory).is_ok_and(|metadata| metadata.is_dir()) {
        return false;
    }
    let Ok(Some(_lock)) = state_lock::try_app_lock(directory) else {
        return false;
    };
    !deadline.is_expired()
        && expected_mtime.is_none_or(|modified| state_mtime(directory) == Some(modified))
        && fs::remove_dir_all(directory).is_ok()
}

#[cfg(test)]
#[path = "state_prune_tests.rs"]
mod tests;
