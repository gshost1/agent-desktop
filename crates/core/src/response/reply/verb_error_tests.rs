use super::VerbError;
use crate::SessionError;

#[test]
fn session_errors_map_to_codes_an_agent_can_act_on() {
    let busy = VerbError::from(SessionError::Busy {
        lock: "/state/sessions/default/lock".into(),
    });
    assert_eq!(busy.code, "timeout");
    assert!(busy.hint.unwrap_or_default().contains("still running"));
    let invalid = VerbError::from(SessionError::InvalidId { id: "Work".into() });
    assert_eq!(invalid.code, "usage");
    assert_eq!(invalid.exit_code(), 2);
    let storage = VerbError::from(SessionError::Storage {
        message: "disk full".into(),
    });
    assert_eq!(storage.code, "internal");
}
