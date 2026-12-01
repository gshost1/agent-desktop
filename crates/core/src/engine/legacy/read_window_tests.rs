use super::super::{fake_adapter::FakeAdapter, legacy_engine::LegacyEngine};
use crate::refs::refs_test_support::HomeGuard;
use crate::{Change, ChangesSince, Deadline, Engine};

#[test]
fn changing_the_window_title_preserves_the_window_body_and_control_keys() {
    let _home = HomeGuard::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let before = engine.model(&app, None, &deadline).unwrap();
    let id = before.windows[0].id;
    let title = "Renamed / #:";
    engine.adapter.windows.lock().unwrap()[0].title = title.into();

    let observation = engine
        .observe(&app, Some(id), Some(before.version), &deadline)
        .unwrap();
    let window = &observation.model.windows[0];
    assert_eq!(window.id, id);
    assert_eq!(window.body, before.windows[0].body);
    assert_eq!(window.title, title);
    let Some(ChangesSince::Changes(changes)) = observation.changes else {
        panic!("expected retained history");
    };
    assert!(matches!(
        changes.records.as_slice(),
        [Change::Title { window, old, new }] if *window == id && old == "Main" && new == title
    ));
}
