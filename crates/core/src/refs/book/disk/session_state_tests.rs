use super::{DiskSessionState, SessionState};
use crate::refs::book::memory_session_state::MemorySessionState;
use crate::refs::refs_test_support::TempDir;
use crate::{AppId, AppModel, Deadline, NodeId, RefNumber, RefOwner, SessionError};

pub(super) fn app(pid: i32) -> AppId {
    AppId {
        pid,
        bundle_id: Some(format!("org.example.app{pid}")),
        name: format!("App {pid}"),
        started_ms: 1_700_000_000_000,
    }
}

pub(super) fn owner(pid: i32, id: u64) -> RefOwner {
    RefOwner {
        app: app(pid),
        id: NodeId(id),
    }
}

pub(super) fn model(app: &AppId, version: u64) -> AppModel {
    AppModel {
        app: app.clone(),
        version,
        windows: vec![],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

fn exercise_session(mut state: impl SessionState) {
    assert_eq!(state.next_number(), RefNumber(1));
    assert_eq!(state.next_number(), RefNumber(1));
    assert_eq!(state.owner(RefNumber(1)), None);
    assert_eq!(state.existing(&owner(1, 50)), None);
    assert_eq!(state.number(&owner(1, 50)).to_string(), "e1");
    assert_eq!(state.number(&owner(1, 7)), RefNumber(2));
    assert_eq!(state.number(&owner(2, 50)), RefNumber(3));
    let mut renamed = owner(1, 50);
    renamed.app.name = "Renamed".into();
    assert_eq!(state.existing(&renamed), Some(RefNumber(1)));
    assert_eq!(state.number(&renamed), RefNumber(1));
    assert_eq!(state.next_number(), RefNumber(4));
    assert_eq!(state.owner(RefNumber(1)), Some(owner(1, 50)));
    assert_eq!(state.owner(RefNumber(2)), Some(owner(1, 7)));
    assert_eq!(state.owner(RefNumber(3)), Some(owner(2, 50)));
    assert_eq!(state.owner(RefNumber(4)), None);

    assert_eq!(state.cursor(&app(1)), None);
    state.record_view(&model(&app(1), 4));
    assert_eq!(state.cursor(&app(2)), None);
    state.record_view(&model(&app(2), 7));
    state.record_view(&model(&app(1), 5));
    assert_eq!(state.cursor(&renamed.app), Some(5));
    assert_eq!(state.cursor(&app(2)), Some(7));
    a_relaunched_app_with_a_reused_pid_has_no_cursor(&mut state);

    assert_eq!(state.current_app(), None);
    state.set_current_app(&app(1));
    assert_eq!(state.current_app(), Some(app(1)));
    state.set_current_app(&app(2));
    assert_eq!(state.current_app(), Some(app(2)));

    assert!(state.notes().is_empty());
    for n in 1..=6 {
        assert_eq!(state.add_note(&format!("note {n}")), Ok(n.min(5)));
    }
    let notes = ["note 2", "note 3", "note 4", "note 5", "note 6"];
    assert_eq!(state.notes(), notes);
    assert_eq!(
        state.add_note(&"é".repeat(81)),
        Err(SessionError::NoteTooLong { max: 80 })
    );
    assert_eq!(state.notes(), notes);
    let max_note = "é".repeat(80);
    assert_eq!(state.add_note(&max_note), Ok(5));
    assert_eq!(state.notes().last(), Some(&max_note));
    state.clear_notes();
    assert!(state.notes().is_empty());
    state.commit().unwrap();
}

#[test]
fn memory_implements_session_behavior() {
    exercise_session(MemorySessionState::new());
}

#[test]
fn disk_implements_session_behavior() {
    let root = TempDir::new();
    exercise_session(
        DiskSessionState::open(&root, "shared", Deadline::standard().unwrap()).unwrap(),
    );
}

#[test]
fn disk_previews_the_next_persisted_number_without_allocating() {
    let root = TempDir::new();
    let deadline = Deadline::standard().unwrap();
    {
        let mut state = DiskSessionState::open(&root, "preview", deadline).unwrap();
        assert_eq!(state.number(&owner(1, 50)), RefNumber(1));
        state.commit().unwrap();
    }
    let mut state = DiskSessionState::open(&root, "preview", deadline).unwrap();
    assert_eq!(state.next_number(), RefNumber(2));
    assert_eq!(state.owner(RefNumber(2)), None);
    assert_eq!(state.number(&owner(2, 30)), RefNumber(2));
}

fn relaunched(app: AppId) -> AppId {
    AppId {
        started_ms: app.started_ms + 1,
        ..app
    }
}

fn a_relaunched_app_with_a_reused_pid_has_no_cursor(state: &mut impl SessionState) {
    assert_eq!(state.cursor(&relaunched(app(1))), None);
    state.record_view(&model(&relaunched(app(1)), 2));
    assert_eq!(state.cursor(&app(1)), Some(5));
    assert_eq!(state.cursor(&relaunched(app(1))), Some(2));
}
