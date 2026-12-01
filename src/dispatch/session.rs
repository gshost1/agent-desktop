use agent_desktop_core::{MemorySessionState, SessionState};

pub(crate) fn open(_id: Option<&str>) -> Box<dyn SessionState> {
    Box::new(MemorySessionState::new())
}
