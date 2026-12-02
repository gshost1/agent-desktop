use super::*;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button, tree},
    legacy_engine::LegacyEngine,
};
use crate::{Anchor, AppId, Deadline, Engine, EngineAction, Item, PointerButton};

pub(super) fn fixture() -> (LegacyEngine<FakeAdapter>, AppId, Deadline) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let mut root = tree("Ready", "axtok1:run");
    let mut panel = minimal_accessibility_node("group", "Secondary");
    let mut report = button("axtok1:report");
    report.identity.name = Some("Run report".into());
    report.identity.value = Some("Ready to go".into());
    panel.children = vec![button("axtok1:second"), report];
    root.children.push(panel);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    (engine, app, deadline)
}

pub(super) fn named(
    name: &str,
    within: Option<NodeId>,
    nth: Option<u32>,
    after: Option<NodeId>,
) -> EngineLocator {
    EngineLocator::Match {
        name: Some(name.into()),
        role: Some("button".into()),
        text: None,
        within: within.map(|id| Anchor::Id { id }),
        nth,
        after: after.map(|id| Anchor::Id { id }),
    }
}

#[test]
fn a_truncated_model_offers_no_locator_window_hint() {
    let _home = LegacyHome::new();
    let engine = LegacyEngine::new(FakeAdapter::new());
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut partial = tree("Ready", "axtok1:run");
    partial.children[0].subtree_truncated = true;
    partial.children[0].children_count = Some(4);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), partial);
    let model = engine.model(&app, None, &deadline).unwrap();
    assert!(model.truncated.is_some());
    assert_eq!(
        locator_window_hint(&model, &Default::default(), &named("Run", None, None, None)),
        None
    );
}

#[test]
fn locate_accepts_text_or_id_anchors_and_reports_their_refusals() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let text_anchor = |text: &str| Anchor::Text { text: text.into() };
    let locate = |within, after| {
        engine.locate(
            &app,
            &EngineLocator::Match {
                name: Some("Run".into()),
                role: Some("button".into()),
                text: None,
                within,
                nth: None,
                after,
            },
            &deadline,
        )
    };
    let ids = locate(None, None).unwrap();
    assert_eq!(locate(Some(text_anchor("ready")), None).unwrap(), ids[..1]);
    assert_eq!(
        locate(Some(text_anchor("Secondary")), None).unwrap(),
        ids[1..]
    );
    assert_eq!(locate(None, Some(text_anchor("ready"))).unwrap(), ids[..1]);
    assert_eq!(locate(None, Some(text_anchor("Panel"))).unwrap(), ids[1..]);
    let ambiguous = locate(None, Some(text_anchor("Run"))).unwrap_err();
    assert_eq!(ambiguous.code, RefusalCode::LocateAmbiguous);
    assert_eq!(ambiguous.candidates, ids);
    for error in [
        locate(None, Some(text_anchor("missing"))).unwrap_err(),
        locate(Some(text_anchor("missing")), None).unwrap_err(),
    ] {
        assert_eq!(error.code, RefusalCode::LocateScopeNotFound);
    }
    assert_eq!(
        locate(Some(Anchor::Id { id: NodeId(1) }), None)
            .unwrap_err()
            .code,
        RefusalCode::StaleRef
    );
    assert_eq!(
        locate(None, Some(Anchor::Id { id: NodeId(1) }))
            .unwrap_err()
            .code,
        RefusalCode::StaleRef
    );
}

#[test]
fn locate_reports_zero_matches_and_returns_only_the_best_normalized_rank() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let locate = |name| engine.locate(&app, &named(name, None, None, None), &deadline);
    let error = locate("zxq").unwrap_err();
    assert_eq!(error.code, RefusalCode::LocateNotFound);
    assert!(error.candidates.is_empty());
    let exact = locate("Run").unwrap();
    let report = locate("run report").unwrap();
    assert_eq!(exact.len(), 2);
    assert_eq!(report.len(), 1);
    assert!(!exact.contains(&report[0]));
    assert_eq!(locate("  RUN *").unwrap(), exact);
}

#[test]
fn locate_matches_text_items_and_control_values_in_document_order() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let model = engine.model(&app, None, &deadline).unwrap();
    let Item::Block(panel) = &model.windows[0].body.items[0] else {
        panic!("expected the fixture panel");
    };
    let Item::Text(text) = &panel.items[0] else {
        panic!("expected the fixture label");
    };
    let locator = EngineLocator::Match {
        name: None,
        role: None,
        text: Some("rEADy".into()),
        within: None,
        nth: None,
        after: None,
    };
    let lower = engine
        .locate(&app, &named("run report", None, None, None), &deadline)
        .unwrap();
    assert_eq!(
        engine.locate(&app, &locator, &deadline).unwrap(),
        vec![text.id, lower[0]]
    );
}

#[test]
fn locate_applies_within_after_and_one_based_nth() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let model = engine.model(&app, None, &deadline).unwrap();
    let Item::Block(secondary) = &model.windows[0].body.items[1] else {
        panic!("expected the secondary fixture panel");
    };
    let Item::Block(first_panel) = &model.windows[0].body.items[0] else {
        panic!("expected the first fixture panel");
    };
    let locate = |locator| engine.locate(&app, &locator, &deadline);
    let matched = locate(named("Run", Some(model.windows[0].id), None, None)).unwrap();
    assert_eq!(matched.len(), 2);
    assert_eq!(
        locate(named("Run", Some(secondary.id), None, None)).unwrap(),
        matched[1..]
    );
    assert_eq!(
        locate(named("Run", None, None, Some(matched[0]))).unwrap(),
        matched[1..]
    );
    let anchor = match &first_panel.items[0] {
        Item::Text(text) => text.id,
        _ => panic!("expected a text anchor before both matches"),
    };
    assert_eq!(
        locate(named("Run", None, None, Some(anchor))).unwrap(),
        matched[..1]
    );
    assert_eq!(
        locate(named("Run", None, Some(2), Some(anchor))).unwrap(),
        matched[1..]
    );
    assert_eq!(
        locate(named("Run", None, None, Some(first_panel.id))).unwrap(),
        matched[1..]
    );
    assert_eq!(
        locate(named("Run", None, Some(3), Some(anchor)))
            .unwrap_err()
            .code,
        RefusalCode::LocateNthOutOfRange
    );
    assert_eq!(
        locate(named("Run", None, Some(2), None)).unwrap(),
        matched[1..]
    );
    for nth in [0, 3] {
        assert_eq!(
            locate(named("Run", None, Some(nth), None))
                .unwrap_err()
                .code,
            RefusalCode::LocateNthOutOfRange
        );
    }
    assert_eq!(
        locate(named("Run", Some(NodeId(1)), None, None))
            .unwrap_err()
            .code,
        RefusalCode::StaleRef
    );
    assert_eq!(
        locate(named("Run", Some(matched[0]), None, None))
            .unwrap_err()
            .code,
        RefusalCode::LocateScopeNotFound
    );
    assert_eq!(
        locate(named("Run", None, None, Some(NodeId(1))))
            .unwrap_err()
            .code,
        RefusalCode::StaleRef
    );
}

#[test]
fn actions_use_the_same_matches_as_locate() {
    let _home = LegacyHome::new();
    let _clock = crate::wait::deadline::VirtualClock::freeze();
    let (engine, app, deadline) = fixture();
    let act = |locator| {
        engine.act(
            &app,
            &Target::Locate { locator },
            &EngineAction::Click {
                count: 1,
                button: PointerButton::Left,
            },
            &deadline,
        )
    };
    let many = named("Run", None, None, None);
    let error = act(many.clone()).unwrap_err();
    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
    assert_eq!(
        error.candidates,
        engine.locate(&app, &many, &deadline).unwrap()
    );
    assert_eq!(
        act(named("Missing", None, None, None)).unwrap_err().code,
        RefusalCode::LocateNotFound
    );
    assert!(engine.adapter.actions.lock().unwrap().is_empty());
    let one = named("Run", None, Some(2), None);
    let id = engine.locate(&app, &one, &deadline).unwrap()[0];
    assert_eq!(act(one).unwrap().target, id);
    assert_eq!(engine.adapter.actions.lock().unwrap().len(), 1);
}

#[test]
fn prefixes_exact_names_and_descriptions_rank_consistently() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let mut export = button("axtok1:export");
    export.identity.name = Some("Export PDF…".into());
    let mut save = button("axtok1:save");
    save.identity.name = Some("Save".into());
    let mut draft = button("axtok1:draft");
    draft.identity.name = Some("Save draft".into());
    let mut icon = button("axtok1:icon");
    icon.identity.name = None;
    icon.identity.description = Some("Save settings".into());
    let mut root = minimal_accessibility_node("window", "Fixture");
    root.children = vec![export, save, draft, icon];
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let model = engine.model(&app, None, &deadline).unwrap();
    let ids: Vec<_> = model.windows[0]
        .body
        .items
        .iter()
        .map(|item| {
            let Item::Control(control) = item else {
                panic!("expected a button");
            };
            control.id
        })
        .collect();
    let locate = |name| engine.locate(&app, &named(name, None, None, None), &deadline);
    assert_eq!(locate("Export").unwrap(), ids[..1]);
    assert_eq!(locate("Save").unwrap(), ids[1..2]);
    assert_eq!(locate("Save   Settings:").unwrap(), ids[3..]);
    assert_eq!(locate("settings").unwrap(), ids[3..]);
    let typo = named("Sav", None, None, None);
    let missed = engine.locate(&app, &typo, &deadline).unwrap_err();
    assert_eq!(missed.code, RefusalCode::LocateNotFound);
    assert_eq!(missed.candidates, ids[1..3]);
    let action = engine.act(
        &app,
        &Target::Locate { locator: typo },
        &EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
        &deadline,
    );
    assert_eq!(action.unwrap_err(), missed);

    let mut named_icon = button("axtok1:settings");
    named_icon.identity.name = Some("Save settings".into());
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .get_mut("w-1")
        .unwrap()
        .children
        .push(named_icon);
    let winner = locate("Save settings").unwrap();
    assert_eq!(winner.len(), 1);
    assert_ne!(winner, ids[3..]);
}

#[test]
fn block_labels_are_exact_case_sensitive_and_report_every_ambiguous_id() {
    let _home = LegacyHome::new();
    let (engine, app, deadline) = fixture();
    let mut root = minimal_accessibility_node("window", "Fixture");
    root.children = ["Messages", "Archive", "Messages"]
        .into_iter()
        .map(|name| minimal_accessibility_node("list", name))
        .collect();
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let model = engine.model(&app, None, &deadline).unwrap();
    let resolve = |label: &str| {
        super::resolve(
            &model,
            &Default::default(),
            &Target::Block {
                label: label.into(),
            },
        )
    };
    let ids: Vec<_> = model.windows[0]
        .body
        .items
        .iter()
        .map(|item| {
            let Item::Block(block) = item else {
                panic!("expected a block");
            };
            block.id
        })
        .collect();
    assert_eq!(resolve("Archive").unwrap(), ids[1]);
    let missing = resolve("archive").unwrap_err();
    assert_eq!(missing.code, RefusalCode::LocateNotFound);
    assert_eq!(
        missing.message,
        "No scrollable block is labelled \"archive\""
    );
    let ambiguous = resolve("Messages").unwrap_err();
    assert_eq!(ambiguous.code, RefusalCode::LocateAmbiguous);
    assert_eq!(ambiguous.candidates, [ids[0], ids[2]]);
    let outcome = engine.act(
        &app,
        &Target::Block {
            label: "Messages".into(),
        },
        &EngineAction::Click {
            count: 1,
            button: PointerButton::Left,
        },
        &deadline,
    );
    assert_eq!(outcome.unwrap_err(), ambiguous);
}
