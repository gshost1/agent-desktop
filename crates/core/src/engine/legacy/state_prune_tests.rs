use crate::engine::legacy::{
    fake_adapter::FakeAdapter, legacy_engine::LegacyEngine, legacy_home::LegacyHome, state_root,
};
use crate::refs::refs_test_support::TempDir;
use crate::storage::state_file::StateFile;
use crate::wait::deadline::VirtualClock;
use crate::{AdapterError, Deadline, Engine, ProcessId, RefusalCode};
use std::fs;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

fn add_state(path: &Path, name: &str, age_order: u64) -> StateFile {
    let file = StateFile::at(path.join(name).join("state.json"));
    file.write(b"{}").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(file.path())
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(age_order))
        .unwrap();
    file
}

#[test]
fn pruning_removes_dead_and_restarted_instances_but_skips_live_unknown_and_locked_folders() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let root = TempDir::new();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    let directory = root.path().join("engine/legacy");
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let dead = add_state(&directory, "90-10", 1);
    let live = add_state(&directory, "91-10", 2);
    let locked = add_state(&directory, "92-10", 3);
    let unknown = add_state(&directory, "93-10", 4);
    let restarted = add_state(&directory, "42-10", 5);
    let invalid = add_state(&directory, "not-a-process", 6);
    let hold = locked.lock(deadline, "test state").unwrap();

    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        let processes = &mut seams.effects.reads.other_processes;
        processes.insert(ProcessId::new(91), Ok(Some(10)));
        processes.insert(
            ProcessId::new(93),
            Err(AdapterError::internal("probe failed")),
        );
    }
    engine.model(&app, None, &deadline).unwrap();
    assert!(!dead.path().parent().unwrap().exists());
    assert!(!restarted.path().parent().unwrap().exists());
    assert!(live.path().is_file());
    assert!(unknown.path().is_file());
    assert!(invalid.path().is_file());
    assert!(locked.path().is_file());
    assert_eq!(deadline.remaining_ms(), 5_000);

    drop(hold);
    engine.model(&app, None, &deadline).unwrap();
    assert!(locked.path().is_file(), "cleanup ran twice on one engine");
    let reopened = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    reopened.model(&app, None, &deadline).unwrap();
    assert!(!locked.path().parent().unwrap().exists());
}

#[test]
fn pruning_caps_app_folders_by_state_mtime_and_preserves_current_and_locked_folders() {
    let _home = LegacyHome::new();
    let root = TempDir::new();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    let directory = root.path().join("engine/legacy");
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let current = add_state(&directory, "42-1700000000345", 1);
    let locked = add_state(&directory, "101-10", 2);
    let oldest_unlocked = add_state(&directory, "164-10", 3);
    let hold = locked.lock(deadline, "test state").unwrap();
    for pid in 102..164 {
        add_state(&directory, &format!("{pid}-10"), 100);
    }
    {
        let mut seams = engine.adapter.seams.lock().unwrap();
        for pid in 101..=164 {
            seams
                .effects
                .reads
                .other_processes
                .insert(ProcessId::new(pid), Ok(Some(10)));
        }
    }

    engine.model(&app, None, &deadline).unwrap();
    assert!(current.path().is_file());
    assert!(locked.path().is_file());
    assert!(!oldest_unlocked.path().parent().unwrap().exists());
    let folders = fs::read_dir(directory)
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().file_type().unwrap().is_dir())
        .count();
    assert_eq!(folders, 64);
    drop(hold);
}

#[test]
fn a_state_open_cannot_acquire_the_app_lock_while_a_prune_holds_the_directory_lock() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let root = TempDir::new();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    let deadline = Deadline::after(100).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let directory = root.path().join("engine/legacy");
    let gate = super::state_lock::try_prune_lock(&directory).unwrap();

    assert_eq!(
        engine.model(&app, None, &deadline).unwrap_err().code,
        RefusalCode::Timeout
    );
    assert!(!directory.join("42-1700000000345").exists());
    drop(gate);
    assert!(
        engine
            .model(&app, None, &Deadline::standard().unwrap())
            .is_ok()
    );
}

#[test]
fn pruning_has_its_own_budget_and_a_new_engine_retries_cut_short_work() {
    let _home = LegacyHome::new();
    let clock = VirtualClock::freeze();
    let root = TempDir::new();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    let folder = add_state(&root.path().join("engine/legacy"), "90-10", 1);
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .other_processes
        .insert(
            ProcessId::new(90),
            Err(AdapterError::timeout("Slow process probe")),
        );
    let deadline = Deadline::after(2_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    engine.model(&app, None, &deadline).unwrap();
    assert_eq!(clock.elapsed(), Duration::from_millis(500));
    assert_eq!(deadline.remaining_ms(), 1_500);
    assert!(folder.path().is_file());
    engine
        .adapter
        .seams
        .lock()
        .unwrap()
        .effects
        .reads
        .other_processes
        .clear();
    engine.model(&app, None, &deadline).unwrap();
    assert!(folder.path().is_file());

    let reopened = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    reopened.model(&app, None, &deadline).unwrap();
    assert!(!folder.path().parent().unwrap().exists());
}

#[test]
fn pruning_does_not_wait_for_the_current_apps_state_lock() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let root = TempDir::new();
    let engine = LegacyEngine::new(FakeAdapter::new()).with_state_root(root.path().into());
    let deadline = Deadline::after(100).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let directory = root.path().join("engine/legacy");
    let current = state_root::app_file(&directory, &app);
    let _lock = current.lock(deadline, "test state").unwrap();
    let dead = add_state(&directory, "90-10", 1);

    assert_eq!(
        engine.model(&app, None, &deadline).unwrap_err().code,
        RefusalCode::Timeout
    );
    assert!(!dead.path().parent().unwrap().exists());
}
