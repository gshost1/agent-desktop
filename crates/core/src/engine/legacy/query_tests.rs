use crate::actions::capability::EXPAND;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button},
    legacy_engine::LegacyEngine,
};
use crate::tree::state::{EXPANDED, HIDDEN};
use crate::{Deadline, Engine, Item};

#[test]
fn search_reports_block_ancestors_and_the_collapsed_disclosure_for_a_hidden_hit() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let mut root = minimal_accessibility_node("window", "Fixture");
    let mut outline = minimal_accessibility_node("outline", "Outline");
    let mut expander = button("axtok1:expander");
    expander.role = "disclosure".into();
    expander.identity.name = Some("Details".into());
    expander.presentation.available_actions = vec![EXPAND.into()];
    let mut hidden = button("axtok1:hidden");
    hidden.identity.name = Some("Hidden match".into());
    hidden.presentation.states.push(HIDDEN.into());
    let mut visible = button("axtok1:visible");
    visible.identity.name = Some("Visible match".into());
    outline.children = vec![expander, hidden, visible];
    root.children.push(outline);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let model = engine.model(&app, None, &deadline).unwrap();
    let window = &model.windows[0];
    let Item::Block(outline) = &window.body.items[0] else {
        panic!("expected an outline");
    };
    let Item::Control(expander) = &outline.items[0] else {
        panic!("expected a disclosure control");
    };
    let Item::Control(hidden) = &outline.items[1] else {
        panic!("expected a hidden control");
    };
    let hits = engine.search(&app, "MATCH", None, &deadline).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].id, Some(hidden.id));
    assert_eq!(hits[0].path, [window.id, outline.id]);
    assert!(!hits[0].visible);
    assert_eq!(hits[0].expander, Some(expander.id));
    assert!(hits[1].visible);
    assert_eq!(hits[1].expander, None);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children[0]
        .children[0]
        .presentation
        .states
        .push(EXPANDED.into());
    let hits = engine.search(&app, "match", None, &deadline).unwrap();
    assert_eq!(hits[0].expander, None);
}
