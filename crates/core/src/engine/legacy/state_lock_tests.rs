use super::{acquire, try_app_lock};
use crate::Deadline;
use crate::refs::refs_test_support::TempDir;
use crate::wait::deadline::VirtualClock;
use std::path::PathBuf;
use std::time::Duration;

fn private_root(name: &str) -> (TempDir, PathBuf) {
    let root = std::env::temp_dir().join(format!(
        "agent-desktop-state-lock-{name}-{}-{}",
        std::process::id(),
        crate::refs::new_snapshot_id()
    ));
    let directory = root.join("42-1700000000000");
    for path in [root.as_path(), directory.as_path()] {
        crate::storage::private_file_parent::ensure_private(path).unwrap();
    }
    (TempDir::adopt(root), directory)
}

#[test]
fn a_lock_released_by_another_holder_is_acquired_even_on_a_frozen_clock() {
    let _clock = VirtualClock::freeze();
    let (root, directory) = private_root("released");
    let held = try_app_lock(&directory).unwrap().expect("first holder");
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        drop(held);
    });

    let lock = acquire(root.path(), &directory, Deadline::standard().unwrap());

    release.join().unwrap();
    assert!(lock.is_ok(), "{:?}", lock.err());
}

#[test]
fn a_lock_that_is_never_released_still_times_out_in_real_time() {
    let _clock = VirtualClock::freeze();
    let (root, directory) = private_root("held");
    let _held = try_app_lock(&directory).unwrap().expect("holder");
    let started = std::time::Instant::now();

    let error = acquire(root.path(), &directory, Deadline::after(150).unwrap()).unwrap_err();

    assert_eq!(error.details.as_ref().unwrap()["kind"], "lock_timeout");
    assert!(started.elapsed() < Duration::from_secs(2));
}
