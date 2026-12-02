use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::shared_tests::{app, model, owner};
use super::*;
use crate::refs::refs_test_support::TempDir;

fn open(root: &Path, session: &str) -> DiskSessionState {
    DiskSessionState::open(root, session, Deadline::standard().unwrap()).unwrap()
}

fn state_path(root: &Path, session: &str) -> PathBuf {
    root.join("sessions").join(session).join("state.json")
}

fn storage_message(result: Result<DiskSessionState, SessionError>) -> String {
    match result {
        Err(SessionError::Storage { message }) => message,
        _ => panic!("expected a session storage error"),
    }
}

#[test]
fn reopens_committed_numbers_cursors_app_and_notes() {
    let root = TempDir::new();
    let mut state = open(&root, "caller");
    assert_eq!(state.number(&owner(1, 50)), RefNumber(1));
    assert_eq!(state.number(&owner(2, 50)), RefNumber(2));
    state.record_view(&model(&app(1), 17));
    state.record_view(&model(&app(2), 4));
    state.set_current_app(&app(2));
    state.add_note("first").unwrap();
    state.add_note("second").unwrap();
    state.commit().unwrap();
    drop(state);

    let mut reopened = open(&root, "caller");
    assert_eq!(reopened.number(&owner(1, 50)), RefNumber(1));
    assert_eq!(reopened.owner(RefNumber(2)), Some(owner(2, 50)));
    assert_eq!(reopened.number(&owner(1, 51)), RefNumber(3));
    assert_eq!(reopened.cursor(&app(1)), Some(17));
    assert_eq!(reopened.cursor(&app(2)), Some(4));
    assert_eq!(reopened.current_app(), Some(app(2)));
    assert_eq!(reopened.notes(), ["first", "second"]);
    reopened.clear_notes();
    reopened.commit().unwrap();
    drop(reopened);
    assert!(open(&root, "caller").notes().is_empty());
}

#[test]
fn a_second_open_waits_until_drop_and_loads_the_committed_state() {
    let root = TempDir::new();
    let mut first = open(&root, "caller");
    assert_eq!(first.number(&owner(1, 50)), RefNumber(1));
    let (started, waiting) = mpsc::channel();
    let (finished, completion) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            started.send(()).unwrap();
            let mut second = open(&root, "caller");
            finished
                .send((second.existing(&owner(1, 50)), second.number(&owner(2, 50))))
                .unwrap();
        });
        waiting.recv().unwrap();
        first.commit().unwrap();
        let while_held = completion.recv_timeout(Duration::from_millis(50));
        drop(first);
        assert_eq!(while_held, Err(mpsc::RecvTimeoutError::Timeout));
        assert_eq!(
            completion.recv().unwrap(),
            (Some(RefNumber(1)), RefNumber(2))
        );
    });
}

#[test]
fn contention_respects_the_deadline_and_names_the_lock_path() {
    let root = TempDir::new();
    let _held = open(&root, "caller");
    let deadline = Deadline::after(20).unwrap();
    let message = match DiskSessionState::open(&root, "caller", deadline) {
        Err(SessionError::Busy { lock }) => lock,
        _ => panic!("expected a busy session"),
    };
    assert!(deadline.is_expired());
    assert!(deadline.elapsed() < Duration::from_secs(2));
    assert!(
        message.contains(
            &*root
                .join("sessions")
                .join("caller")
                .join("lock")
                .to_string_lossy()
        )
    );
}

#[test]
fn sessions_have_independent_locks_and_state() {
    let root = TempDir::new();
    let mut first = open(&root, "first");
    assert_eq!(first.number(&owner(1, 50)), RefNumber(1));
    first.record_view(&model(&app(1), 17));
    first.set_current_app(&app(1));
    first.add_note("private to first").unwrap();
    first.commit().unwrap();
    let mut second = open(&root, "second");
    assert_eq!(second.number(&owner(1, 3)), RefNumber(1));
    assert_eq!(second.existing(&owner(1, 50)), None);
    assert_eq!(second.cursor(&app(1)), None);
    assert_eq!(second.current_app(), None);
    assert!(second.notes().is_empty());
    second.commit().unwrap();
}

#[test]
fn no_commit_leaves_the_old_file_or_its_absence_unchanged() {
    let root = TempDir::new();
    let path = state_path(&root, "caller");
    let mut fresh = open(&root, "caller");
    fresh.number(&owner(1, 50));
    assert!(!path.exists());
    drop(fresh);
    assert!(!path.exists());

    let mut state = open(&root, "caller");
    assert_eq!(state.number(&owner(1, 7)), RefNumber(1));
    state.commit().unwrap();
    let before = fs::read(&path).unwrap();
    state.number(&owner(1, 50));
    state.record_view(&model(&app(1), 4));
    state.set_current_app(&app(1));
    state.add_note("uncommitted").unwrap();
    drop(state);
    assert_eq!(fs::read(path).unwrap(), before);
    let mut reopened = open(&root, "caller");
    assert_eq!(reopened.existing(&owner(1, 50)), None);
    assert_eq!(reopened.cursor(&app(1)), None);
    assert_eq!(reopened.current_app(), None);
    assert!(reopened.notes().is_empty());
    assert_eq!(reopened.number(&owner(1, 51)), RefNumber(2));
}

#[test]
fn cap_evicts_the_lowest_numbers_and_does_not_reuse_them() {
    let root = TempDir::new();
    let mut state = open(&root, "caller");
    let cap = MAX_OWNERS as u64;
    assert_eq!(cap, 50_000);
    for id in 1..=cap + 2 {
        assert_eq!(state.number(&owner(1, id)), RefNumber(id));
    }
    assert_eq!(state.owner(RefNumber(1)), None);
    assert_eq!(state.owner(RefNumber(2)), None);
    assert_eq!(state.owner(RefNumber(3)), Some(owner(1, 3)));
    assert_eq!(state.existing(&owner(1, 1)), None);
    state.commit().unwrap();
    drop(state);
    let mut reopened = open(&root, "caller");
    assert_eq!(reopened.owner(RefNumber(2)), None);
    assert_eq!(reopened.owner(RefNumber(cap + 2)), Some(owner(1, cap + 2)));
    assert_eq!(reopened.number(&owner(1, 1)), RefNumber(cap + 3));
    assert_eq!(reopened.owner(RefNumber(3)), None);
    assert_eq!(reopened.owner(RefNumber(4)), Some(owner(1, 4)));
}

#[test]
fn corrupt_and_unsupported_state_is_refused_without_overwriting() {
    let root = TempDir::new();
    let path = state_path(&root, "caller");
    let mut state = open(&root, "caller");
    state.number(&owner(1, 50));
    state.commit().unwrap();
    drop(state);
    let original: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(original["format_version"], 4);
    let mut future = original.clone();
    future["format_version"] = 99.into();
    let mut older = original.clone();
    older["format_version"] = 1.into();
    let mut future_shape = original.clone();
    future_shape["format_version"] = 5.into();
    future_shape["owners"] = "a new shape".into();
    let mut invalid_owners = original.clone();
    invalid_owners["last_number"] = 0.into();
    let mut duplicate_owner = original.clone();
    let first_owner = duplicate_owner["owners"][0].clone();
    let mut second_owner = first_owner.clone();
    second_owner[0] = 2.into();
    duplicate_owner["owners"] = serde_json::json!([first_owner, second_owner]);
    duplicate_owner["last_number"] = 2.into();
    let mut unordered_owners = original.clone();
    let mut later = first_owner.clone();
    later[0] = 2.into();
    later[1]["id"] = 51.into();
    unordered_owners["owners"] = serde_json::json!([later, first_owner]);
    unordered_owners["last_number"] = 2.into();
    let mut too_many_notes = original.clone();
    too_many_notes["notes"] = serde_json::json!(["1", "2", "3", "4", "5", "6"]);
    let mut long_note = original;
    long_note["notes"] = serde_json::json!(["x".repeat(81)]);
    for (bytes, reason) in [
        (b"{".to_vec(), "decode"),
        (
            serde_json::to_vec(&future).unwrap(),
            "unsupported format version 99",
        ),
        (
            serde_json::to_vec(&older).unwrap(),
            "unsupported format version 1",
        ),
        (
            serde_json::to_vec(&future_shape).unwrap(),
            "unsupported format version 5",
        ),
        (
            serde_json::to_vec(&invalid_owners).unwrap(),
            "invalid ref owner map",
        ),
        (
            serde_json::to_vec(&duplicate_owner).unwrap(),
            "invalid ref owner map",
        ),
        (
            serde_json::to_vec(&unordered_owners).unwrap(),
            "invalid ref owner map",
        ),
        (
            serde_json::to_vec(&too_many_notes).unwrap(),
            "invalid pinned notes",
        ),
        (
            serde_json::to_vec(&long_note).unwrap(),
            "invalid pinned notes",
        ),
    ] {
        fs::write(&path, &bytes).unwrap();
        let message = storage_message(DiskSessionState::open(
            &root,
            "caller",
            Deadline::standard().unwrap(),
        ));
        assert!(message.contains(&*path.to_string_lossy()), "{message}");
        assert!(message.contains(reason), "{message}");
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn reads_previous_state_without_identity_and_persists_new_identity_and_app_clear() {
    let root = TempDir::new();
    let path = state_path(&root, "caller");
    let mut state = open(&root, "caller");
    let owner = owner(1, 50);
    let number = state.number(&owner);
    state.set_current_app(&owner.app);
    state.commit().unwrap();
    drop(state);
    let mut previous: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    previous["format_version"] = 2.into();
    previous.as_object_mut().unwrap().remove("identities");
    fs::write(&path, serde_json::to_vec(&previous).unwrap()).unwrap();

    let mut state = open(&root, "caller");
    assert_eq!(state.owner(number), Some(owner));
    assert_eq!(state.ref_identity(number), None);
    state.remember_ref_identity(number, "[e1 button Save]".into());
    state.clear_current_app();
    state.commit().unwrap();
    drop(state);

    let state = open(&root, "caller");
    assert_eq!(
        state.ref_identity(number).as_deref(),
        Some("[e1 button Save]")
    );
    assert_eq!(state.current_app(), None);
    let current: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(current["format_version"], 4);
}

#[test]
fn an_exhausted_counter_never_wraps_or_commits_the_failed_allocation() {
    let root = TempDir::new();
    let mut state = open(&root, "caller");
    state.number(&owner(1, 50));
    state.commit().unwrap();
    let path = state_path(&root, "caller");
    let before = fs::read(&path).unwrap();
    state.data.last_number = u64::MAX;
    assert_eq!(state.number(&owner(1, 51)), RefNumber(0));
    assert_eq!(state.owner(RefNumber(0)), None);
    assert_eq!(state.owner(RefNumber(1)), Some(owner(1, 50)));
    assert!(matches!(state.commit(), Err(SessionError::Storage { .. })));
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn validates_id_before_creating_any_path() {
    let root = TempDir::new();
    for invalid in [
        "",
        ".",
        "..",
        "a/b",
        "a\\b",
        "é",
        "a.b",
        "with space",
        &"a".repeat(65),
        "Work",
        "DEFAULT",
        "con",
        "lpt1",
    ] {
        assert!(
            matches!(
                DiskSessionState::open(&root, invalid, Deadline::standard().unwrap()),
                Err(SessionError::InvalidId { ref id }) if id == invalid
            ),
            "{invalid:?}"
        );
    }
    assert!(!root.join("sessions").exists());
    for valid in ["a", "ab0_-", "console", &"a".repeat(64)] {
        assert!(open(&root, valid).current_app().is_none());
    }
}

#[test]
fn the_session_id_comes_from_the_flag_then_the_environment_then_default() {
    let parent = TempDir::new();
    let root = parent.join("deskref-root");
    assert_eq!(select_session(None, None), Ok("default"));
    assert_eq!(
        select_session(None, Some(OsStr::new("environment"))),
        Ok("environment")
    );
    assert_eq!(
        select_session(Some("explicit"), Some(OsStr::new("environment"))),
        Ok("explicit")
    );
    open(&root, "default").commit().unwrap();
    assert!(state_path(&root, "default").is_file());
}

#[test]
fn creates_private_directories_and_files_on_unix() {
    if std::env::consts::FAMILY != "unix" {
        return;
    }
    let parent = TempDir::new();
    let root = parent.join("deskref-root");
    open(&root, "default").commit().unwrap();
    let sessions = root.join("sessions");
    let session = sessions.join("default");
    for (path, mode) in [
        (root, "drwx------"),
        (sessions, "drwx------"),
        (session.clone(), "drwx------"),
        (session.join("lock"), "-rw-------"),
        (session.join("state.json"), "-rw-------"),
    ] {
        let output = std::process::Command::new("ls")
            .arg("-ld")
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", path.display());
        assert!(
            output.stdout.starts_with(mode.as_bytes()),
            "{}",
            path.display()
        );
    }
}

#[test]
fn disk_session_record_view_preserves_model_across_reopen() {
    let root = TempDir::new();
    let app = app(1);
    let viewed = model(&app, 7);
    let mut state = open(&root, "caller");
    state.record_view(&viewed);
    state.commit().unwrap();
    drop(state);

    let reopened = open(&root, "caller");
    assert_eq!(reopened.cursor(&app), Some(7));
    assert_eq!(reopened.model(&app, 7), Some(viewed.clone()));
    assert_eq!(reopened.latest_model(&app), Some(viewed));
}
