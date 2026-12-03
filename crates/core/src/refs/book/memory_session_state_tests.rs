use super::MemorySessionState;
use crate::contract::app_id::AppId;
use crate::contract::node_id::NodeId;
use crate::refs::book::ref_number::RefNumber;
use crate::refs::book::ref_owner::RefOwner;
use crate::refs::book::session_error::SessionError;
use crate::refs::book::session_state::SessionState;

fn app(pid: i32) -> AppId {
    AppId {
        pid,
        bundle_id: None,
        name: format!("App {pid}"),
        started_ms: 1_764_547_200_000,
    }
}

fn owner(pid: i32, id: u64) -> RefOwner {
    RefOwner {
        app: app(pid),
        id: NodeId(id),
    }
}

#[test]
fn numbers_are_dense_in_first_print_order_and_stable() {
    let mut state = MemorySessionState::new();
    assert_eq!(state.number(&owner(1, 50)), RefNumber(1));
    assert_eq!(state.number(&owner(1, 7)), RefNumber(2));
    assert_eq!(state.number(&owner(1, 50)), RefNumber(1));
    assert_eq!(state.existing(&owner(1, 99)), None);
    assert_eq!(state.owner(RefNumber(2)), Some(owner(1, 7)));
    assert_eq!(state.owner(RefNumber(3)), None);
}

#[test]
fn one_counter_spans_apps_and_the_same_node_id_in_two_apps_gets_two_refs() {
    let mut state = MemorySessionState::new();
    assert_eq!(state.number(&owner(1, 5)), RefNumber(1));
    assert_eq!(state.number(&owner(2, 5)), RefNumber(2));
    assert_eq!(state.owner(RefNumber(2)), Some(owner(2, 5)));
}

#[test]
fn cursors_are_per_app() {
    let mut state = MemorySessionState::new();
    state.seed_cursor(&app(1), 4);
    assert_eq!(state.cursor(&app(1)), Some(4));
    assert_eq!(state.cursor(&app(2)), None);
}

#[test]
fn a_sixth_note_evicts_the_oldest_and_a_long_note_is_refused() {
    let mut state = MemorySessionState::new();
    for n in 1..=6 {
        assert_eq!(state.add_note(&format!("note {n}")), Ok(n.min(5)));
    }
    assert_eq!(state.notes().first().map(String::as_str), Some("note 2"));
    assert_eq!(
        state.add_note(&"x".repeat(81)),
        Err(SessionError::NoteTooLong { max: 80 })
    );
    assert_eq!(state.add_note(&"é".repeat(80)), Ok(5));
    state.clear_notes();
    assert!(state.notes().is_empty());
}

#[test]
fn an_exhausted_counter_gives_no_number_and_refuses_the_commit() {
    let mut state = MemorySessionState::new();
    state.last_number = u64::MAX;
    assert_eq!(state.next_number(), RefNumber(0));
    assert!(state.commit().is_ok());
    assert_eq!(state.number(&owner(1, 5)), RefNumber(0));
    assert_eq!(state.owner(RefNumber(0)), None);
    assert!(matches!(state.commit(), Err(SessionError::Storage { .. })));
}
