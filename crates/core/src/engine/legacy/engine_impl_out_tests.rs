use crate::engine::legacy::{
    fake_adapter::FakeAdapter, legacy_engine::LegacyEngine, legacy_home::LegacyHome,
};
use crate::wait::deadline::VirtualClock;
use crate::{Deadline, Engine};

#[test]
fn a_complete_search_and_read_carry_no_truncation() {
    let _home = LegacyHome::new();
    let _clock = VirtualClock::freeze();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::after(600).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let found = engine.search(&app, "Other", None, &deadline).unwrap();
    assert!(!found.hits.is_empty());
    assert_eq!(found.truncated, None);
    assert_eq!(engine.read(&app, None, &deadline).unwrap().truncated, None);
}
