use super::tests::{fixture, named};
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::fake_adapter::button;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::{Engine, EngineLocator, RefusalCode};

#[test]
fn closest_looks_at_text_without_a_name_and_skips_role_only_queries() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let mut root = minimal_accessibility_node("window", "Fixture");
    let mut save = button("axtok1:save");
    save.identity.name = Some("Save".into());
    let mut misleading = button("axtok1:misleading");
    misleading.identity.name = Some("Checkbox".into());
    root.children = vec![save, misleading];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let saved = engine
        .locate(&app, &named("Save", None, None, None), &deadline)
        .unwrap()[0];
    let locate = |text: Option<&str>| {
        engine
            .locate(
                &app,
                &EngineLocator::Match {
                    name: None,
                    role: Some("checkbox".into()),
                    text: text.map(str::to_owned),
                    within: None,
                    nth: None,
                    after: None,
                },
                &deadline,
            )
            .unwrap_err()
    };
    let miss = locate(Some("Sav"));
    assert_eq!(miss.code, RefusalCode::LocateNotFound);
    assert_eq!(miss.candidates, [saved]);
    let miss = locate(None);
    assert_eq!(miss.code, RefusalCode::LocateNotFound);
    assert!(miss.candidates.is_empty());
}
