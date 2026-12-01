use super::super::{
    fake_adapter::{FakeAdapter, button},
    legacy_engine::LegacyEngine,
    locate_scope::anchor,
    model_walk::{self, ModelNode},
};
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::{
    AccessibilityNode, Anchor, AppId, AppModel, Deadline, Engine, EngineAction, EngineLocator,
    NodeId, PointerButton, RefusalCode, Target,
};

fn fixture(
    children: Vec<AccessibilityNode>,
) -> (LegacyEngine<FakeAdapter>, AppId, Deadline, AppModel) {
    let engine = LegacyEngine::new(FakeAdapter::new());
    let root = node("window", "Fixture", children);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let deadline = Deadline::standard().unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let model = engine.model(&app, None, &deadline).unwrap();
    (engine, app, deadline, model)
}

fn node(role: &str, name: &str, children: Vec<AccessibilityNode>) -> AccessibilityNode {
    let mut node = minimal_accessibility_node(role, name);
    node.children = children;
    node
}

fn control(role: &str, name: &str, number: u32) -> AccessibilityNode {
    let mut node = button(&format!("axtok1:{number}"));
    node.role = role.into();
    node.identity.name = Some(name.into());
    node
}

fn text(name: &str) -> AccessibilityNode {
    node("statictext", name, Vec::new())
}

fn locator(
    name: Option<&str>,
    role: Option<&str>,
    within: Option<Anchor>,
    nth: Option<u32>,
) -> EngineLocator {
    EngineLocator::Match {
        name: name.map(str::to_owned),
        role: role.map(str::to_owned),
        text: None,
        within,
        nth,
        after: None,
    }
}

fn text_scope(text: &str) -> Option<Anchor> {
    Some(Anchor::Text { text: text.into() })
}

fn control_ids(model: &AppModel) -> Vec<NodeId> {
    let mut ids = Vec::new();
    model_walk::visit(model, |_, _, node| {
        if let ModelNode::Control(control) = node {
            ids.push(control.id);
        }
    });
    ids
}

#[test]
fn normalized_labels_rank_like_tabref_and_mid_word_names_do_not_match() {
    let _home = LegacyHome::new();
    let mut exact_description = control("button", "▲", 2);
    exact_description.identity.description = Some("Price".into());
    let mut description_words = control("button", "▼", 5);
    description_words.identity.description = Some("Unit price in dollars".into());
    let (engine, app, deadline, model) = fixture(vec![
        control("button", "Price *", 1),
        exact_description,
        control("button", "Price ($) :", 3),
        control("button", "Unit price", 4),
        description_words,
        control("link", "Saved items", 6),
        control("link", "Presave", 7),
    ]);
    let ids = control_ids(&model);
    let locate = |name, role| {
        engine.locate(
            &app,
            &locator(Some(name), Some(role), None, None),
            &deadline,
        )
    };
    assert_eq!(locate("  PRICE :", "button").unwrap(), ids[..1]);
    assert_eq!(locate("  Price   ($) : ", "button").unwrap(), ids[2..3]);
    assert_eq!(locate("dollars", "button").unwrap(), ids[4..5]);
    assert_eq!(
        locate("save", "link").unwrap_err().code,
        RefusalCode::LocateNotFound
    );

    for winner in 1..5 {
        engine
            .adapter
            .trees
            .lock()
            .unwrap()
            .get_mut("w-1")
            .unwrap()
            .children
            .remove(0);
        assert_eq!(locate("price", "button").unwrap(), ids[winner..=winner]);
    }
}

#[test]
fn closest_tabref_labels_keep_score_order_and_remove_repeats() {
    let _home = LegacyHome::new();
    let (engine, app, deadline, model) = fixture(vec![
        control("button", "Back", 1),
        control("button", "Save", 2),
        control("button", "Save", 3),
        control("button", "Saved searches", 4),
        control("button", "Zebra", 5),
        control("button", "Price ($)", 6),
        control("button", "Quantity", 7),
    ]);
    let ids = control_ids(&model);
    let close = |name| {
        let error = engine
            .locate(&app, &locator(Some(name), None, None, None), &deadline)
            .unwrap_err();
        assert_eq!(error.code, RefusalCode::LocateNotFound);
        error.candidates
    };
    assert_eq!(close("Sav"), vec![ids[1], ids[3]]);
    assert!(close("Pirce").is_empty());
    assert!(close("").is_empty());
}

#[test]
fn scope_text_ranks_whole_text_then_words_then_substrings_and_reports_ties() {
    let _home = LegacyHome::new();
    let mut value = control("textfield", "Input", 1);
    value.identity.value = Some("Row 1".into());
    let (engine, app, deadline, model) = fixture(vec![
        text("Row 10"),
        text("Edit Row 1 (low)"),
        value,
        text("Row 1"),
    ]);
    let query = " ROW 1 :";
    let mut ids = Vec::new();
    model_walk::visit(&model, |_, _, node| {
        if !matches!(node, ModelNode::Block(_)) {
            ids.push(node.id());
        }
    });
    let tie = anchor(&model, query).unwrap_err();
    assert_eq!(tie.code, RefusalCode::LocateAmbiguous);
    assert_eq!(tie.candidates, ids[2..]);
    for last in (1..=3).rev() {
        engine
            .adapter
            .trees
            .lock()
            .unwrap()
            .get_mut("w-1")
            .unwrap()
            .children
            .truncate(last);
        let model = engine.model(&app, None, &deadline).unwrap();
        assert_eq!(anchor(&model, query).unwrap(), ids[last - 1]);
    }
    assert_eq!(
        anchor(&model, "missing").unwrap_err().code,
        RefusalCode::LocateScopeNotFound
    );
}

#[test]
fn row_text_scope_keeps_edits_in_their_own_row_and_reports_a_tie() {
    let _home = LegacyHome::new();
    let row = |label: &str, children| node("row", label, children);
    let (engine, app, deadline, model) = fixture(vec![node(
        "table",
        "Records",
        vec![
            row("", vec![text("Row 1")]),
            row("", vec![text("Row 10"), control("link", "Edit", 1)]),
            row(
                "",
                vec![
                    control("link", "Edit", 2),
                    text("Hoodie"),
                    control("link", "Edit", 3),
                ],
            ),
        ],
    )]);
    let ids = control_ids(&model);
    let target = |marker| locator(Some("Edit"), Some("link"), text_scope(marker), None);
    assert_eq!(
        engine
            .locate(&app, &target("Row 1"), &deadline)
            .unwrap_err()
            .code,
        RefusalCode::LocateNotFound
    );
    assert_eq!(
        engine.locate(&app, &target("Row 10"), &deadline).unwrap(),
        ids[..1]
    );
    let tied = target("Hoodie");
    assert_eq!(engine.locate(&app, &tied, &deadline).unwrap(), ids[1..]);
    let error = engine
        .act(&app, &Target::Locate { locator: tied }, &click(), &deadline)
        .unwrap_err();
    assert_eq!(error.code, RefusalCode::LocateAmbiguous);
    assert_eq!(error.candidates, ids[1..]);
}

#[test]
fn card_and_form_scopes_keep_adjacent_records_separate() {
    let _home = LegacyHome::new();
    let card = |title: &str, child| node("group", "", vec![text(title), child]);
    let form = |inside| node("form", "", inside);
    let (engine, app, deadline, model) = fixture(vec![
        card("Widget A", control("button", "Add", 1)),
        card("Widget B", text("Sold out")),
        card("Widget C", control("button", "Add", 2)),
        form(vec![text("Shipping"), control("button", "Save", 3)]),
        form(vec![text("Billing")]),
        control("button", "Save", 4),
    ]);
    let ids = control_ids(&model);
    let locate = |name, scope| {
        engine.locate(
            &app,
            &locator(Some(name), None, text_scope(scope), None),
            &deadline,
        )
    };
    assert_eq!(
        locate("Add", "Widget B").unwrap_err().code,
        RefusalCode::LocateNotFound
    );
    assert_eq!(locate("Add", "Widget C").unwrap(), ids[1..2]);
    assert_eq!(locate("Save", "Shipping").unwrap(), ids[2..3]);
    assert_eq!(
        locate("Save", "Billing").unwrap_err().code,
        RefusalCode::LocateNotFound
    );
}

#[test]
fn a_row_id_cannot_reach_a_sibling_control_but_the_record_id_can() {
    let _home = LegacyHome::new();
    let (engine, app, deadline, model) = fixture(vec![node(
        "group",
        "Record",
        vec![
            node("row", "Mug", vec![text("9.50")]),
            control("button", "Edit", 1),
        ],
    )]);
    let locate = |scope| {
        engine.locate(
            &app,
            &locator(Some("Edit"), None, Some(Anchor::Id { id: scope }), None),
            &deadline,
        )
    };
    assert_eq!(
        locate(anchor(&model, "Mug").unwrap()).unwrap_err().code,
        RefusalCode::LocateNotFound
    );
    assert_eq!(
        locate(anchor(&model, "Record").unwrap()).unwrap(),
        control_ids(&model)
    );
}

#[test]
fn typed_locators_support_name_only_role_only_and_role_with_scope_and_nth() {
    let _home = LegacyHome::new();
    let (engine, app, deadline, model) = fixture(vec![node(
        "group",
        "Row 3",
        vec![
            control("button", "Save", 1),
            control("link", "Save", 2),
            control("button", "Save", 3),
            control("button", "link", 4),
            control("textfield", "Input", 5),
        ],
    )]);
    let ids = control_ids(&model);
    let row = || text_scope("Row 3");
    let locate = |locator| engine.locate(&app, &locator, &deadline);
    assert_eq!(
        locate(locator(Some("Save"), None, None, None)).unwrap(),
        ids[..3]
    );
    assert_eq!(
        locate(locator(Some("Save"), Some("button"), row(), Some(2))).unwrap(),
        ids[2..3]
    );
    assert_eq!(
        locate(locator(Some("link"), None, None, None)).unwrap(),
        ids[3..4]
    );
    assert_eq!(
        locate(locator(None, Some("textbox"), row(), None)).unwrap(),
        ids[4..]
    );
    assert_eq!(
        locate(locator(Some("Save"), Some("button"), row(), Some(0)))
            .unwrap_err()
            .code,
        RefusalCode::LocateNthOutOfRange
    );
}

fn click() -> EngineAction {
    EngineAction::Click {
        count: 1,
        button: PointerButton::Left,
    }
}
