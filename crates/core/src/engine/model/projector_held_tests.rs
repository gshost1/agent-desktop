use crate::engine::model::model_test_support::{SeqIds, app_id, named_node, node};
use crate::engine::model::{
    ProjectRequest, Projection, WindowSource, apply, check_order, diff, project,
};
use crate::tree::state::{SECURE, SECURE_VALUE_MASK};
use crate::{AccessibilityNode, AppModel, BlockKind, Change, Item, WindowKind};

fn project_root(root: &AccessibilityNode, version: u64, ids: &mut SeqIds) -> Projection {
    project(
        ProjectRequest {
            app: app_id(10),
            version,
            windows: vec![WindowSource {
                root,
                key: "win-1".to_string(),
                kind: WindowKind::Window,
                title: "Held".to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        ids,
    )
    .expect("project")
}

fn actionable(role: &str, name: &str, token: &str) -> AccessibilityNode {
    let mut item = named_node(role, name);
    item.ref_id = Some(format!("@{token}"));
    item.identity.retained_object = Some(format!("axtok1:{token}"));
    item
}

fn window_with(children: Vec<AccessibilityNode>) -> AccessibilityNode {
    let mut root = node("window");
    root.children = children;
    root
}

fn body(model: &AppModel) -> &[Item] {
    &model.windows[0].body.items
}

#[test]
fn a_held_control_with_its_own_contents_nests_a_second_held_block() {
    let mut inner = actionable("button", "Options", "options");
    inner.children.push(actionable("link", "Help", "help"));
    let mut outer = actionable("textfield", "Search", "search");
    outer.children.push(inner);
    let projection = project_root(&window_with(vec![outer]), 1, &mut SeqIds::new());
    let [Item::Control(search), Item::Block(held)] = body(&projection.model) else {
        panic!("control then held block: {:?}", body(&projection.model));
    };
    assert_eq!(held.kind, BlockKind::Held { owner: search.id });
    let [Item::Control(options), Item::Block(nested)] = &held.items[..] else {
        panic!(
            "the held control carries its own held block: {:?}",
            held.items
        );
    };
    assert_eq!(nested.kind, BlockKind::Held { owner: options.id });
    assert!(matches!(&nested.items[..], [Item::Control(help)] if help.name == "Help"));
}

#[test]
fn a_secure_field_inside_a_held_block_shows_only_the_mask() {
    let password = "hunter2-correct-horse";
    let mut secret = actionable("textfield", "Password", "pw");
    secret.identity.value = Some(password.to_string());
    secret.presentation.states = vec![SECURE.to_string()];
    let mut login = actionable("button", "Sign in", "signin");
    login.children.push(secret);
    let projection = project_root(&window_with(vec![login]), 1, &mut SeqIds::new());
    let json = serde_json::to_string(&projection.model).unwrap();
    assert!(!json.contains(password), "{json}");
    let [_, Item::Block(held)] = body(&projection.model) else {
        panic!("held block expected");
    };
    assert!(matches!(
        &held.items[..],
        [Item::Control(field)] if field.value.as_deref() == Some(SECURE_VALUE_MASK)
    ));
}

#[test]
fn a_held_block_appears_with_the_first_descendant_and_leaves_with_the_last() {
    let mut ids = SeqIds::new();
    let bare = actionable("textfield", "Search", "search");
    let mut holding = bare.clone();
    holding
        .children
        .push(actionable("button", "Clear", "clear"));
    let before = project_root(&window_with(vec![bare.clone()]), 1, &mut ids).model;
    let during = project_root(&window_with(vec![holding]), 2, &mut ids).model;
    let after = project_root(&window_with(vec![bare]), 3, &mut ids).model;

    let appears = diff(&before, &during);
    assert!(appears.iter().any(|record| matches!(
        record,
        Change::Added { item: Item::Block(block), .. } if matches!(block.kind, BlockKind::Held { .. })
    )));
    check_order(&before, &appears).expect("appearing held block is in order");
    assert_eq!(apply(&before, &appears, during.version).unwrap(), during);

    let leaves = diff(&during, &after);
    assert!(leaves.iter().any(|record| matches!(
        record,
        Change::Removed { item: Item::Block(block), .. } if matches!(block.kind, BlockKind::Held { .. })
    )));
    check_order(&during, &leaves).expect("leaving held block is in order");
    assert_eq!(apply(&during, &leaves, after.version).unwrap(), after);
}

fn texts(items: &[Item], out: &mut Vec<String>) {
    for item in items {
        match item {
            Item::Text(text) => out.push(text.text.clone()),
            Item::Block(block) => texts(&block.items, out),
            Item::Control(_) => {}
        }
    }
}

#[test]
fn a_scroll_area_with_a_ref_projects_as_a_block_that_keeps_its_text_and_its_ref() {
    let mut status = node("group");
    status.children.push(named_node("statictext", "set"));
    let mut readout = named_node("statictext", "click-status");
    readout.identity.value = Some("click-1".to_string());
    let mut scroll = actionable("scrollarea", "fixture-title", "scroll");
    scroll.presentation.available_actions = vec!["Scroll".to_string()];
    scroll.children = vec![
        actionable("button", "primary-button", "primary"),
        readout,
        status,
    ];
    let projection = project_root(&window_with(vec![scroll]), 1, &mut SeqIds::new());
    let [Item::Block(area)] = body(&projection.model) else {
        panic!(
            "the scroll area is one block: {:?}",
            body(&projection.model)
        );
    };
    assert_eq!(area.label.as_deref(), Some("fixture-title"));
    assert!(!matches!(area.kind, BlockKind::Held { .. }));
    let mut shown = Vec::new();
    texts(&area.items, &mut shown);
    assert_eq!(
        shown,
        vec!["click-status: click-1".to_string(), "set".to_string()]
    );
    let scroll_refs: Vec<_> = projection
        .refs
        .iter()
        .filter(|(_, reference)| reference == "@scroll")
        .collect();
    assert_eq!(scroll_refs, vec![&(area.id, "@scroll".to_string())]);
}

#[test]
fn a_clickable_group_with_text_stays_a_control_that_locators_can_name() {
    let mut card = actionable("group", "Settings", "card");
    card.presentation.available_actions = vec!["Click".to_string(), "SetFocus".to_string()];
    card.children
        .push(named_node("statictext", "Open settings"));
    let projection = project_root(&window_with(vec![card]), 1, &mut SeqIds::new());
    assert!(
        matches!(body(&projection.model), [Item::Control(control)] if control.name == "Settings"),
        "{:?}",
        body(&projection.model)
    );
}

#[test]
fn an_unlabelled_anchor_with_one_item_keeps_its_block_and_its_ref() {
    let mut anchor = actionable("scrollarea", "", "anchor");
    anchor.identity.name = None;
    anchor.children.push(named_node("statictext", "only line"));
    let projection = project_root(&window_with(vec![anchor]), 1, &mut SeqIds::new());
    let [Item::Block(block)] = body(&projection.model) else {
        panic!("the anchor is not elided: {:?}", body(&projection.model));
    };
    assert_eq!(projection.refs, vec![(block.id, "@anchor".to_string())]);
}

#[test]
fn a_ref_bearing_container_with_nothing_to_show_stays_a_control() {
    let mut scroll = actionable("scrollarea", "", "scroll");
    scroll.identity.name = None;
    scroll.children.push(node("group"));
    let projection = project_root(&window_with(vec![scroll]), 1, &mut SeqIds::new());
    assert!(
        matches!(body(&projection.model), [Item::Control(_)]),
        "{:?}",
        body(&projection.model)
    );
}

#[test]
fn a_ref_bearing_row_stays_a_control_holding_its_cells() {
    let mut row = actionable("row", "list-item-1", "row");
    row.children.push(actionable("cell", "list-item-1", "cell"));
    let projection = project_root(&window_with(vec![row]), 1, &mut SeqIds::new());
    assert!(
        matches!(
            body(&projection.model),
            [Item::Control(_), Item::Block(held)] if matches!(held.kind, BlockKind::Held { .. })
        ),
        "{:?}",
        body(&projection.model)
    );
}

#[test]
fn a_text_leaf_whose_value_repeats_its_name_shows_it_once() {
    let mut line = named_node("statictext", "Ready");
    line.identity.value = Some("Ready".to_string());
    let projection = project_root(&window_with(vec![line]), 1, &mut SeqIds::new());
    assert!(
        matches!(body(&projection.model), [Item::Text(text)] if text.text == "Ready"),
        "{:?}",
        body(&projection.model)
    );
}

#[test]
fn a_readout_named_by_its_value_reads_its_description_as_the_label() {
    let mut readout = named_node("statictext", "empty");
    readout.identity.value = Some("empty".to_string());
    readout.identity.description = Some("secure-echo".to_string());
    let projection = project_root(&window_with(vec![readout]), 1, &mut SeqIds::new());
    assert!(
        matches!(body(&projection.model), [Item::Text(text)] if text.text == "secure-echo: empty"),
        "{:?}",
        body(&projection.model)
    );
}

fn leaf(
    role: &str,
    name: Option<&str>,
    value: &str,
    description: Option<&str>,
) -> AccessibilityNode {
    let mut node = node(role);
    node.identity.name = name.map(str::to_string);
    node.identity.value = Some(value.to_string());
    node.identity.description = description.map(str::to_string);
    node
}

fn leaf_texts(leaves: Vec<AccessibilityNode>) -> Vec<String> {
    let projection = project_root(&window_with(leaves), 1, &mut SeqIds::new());
    let mut shown = Vec::new();
    texts(body(&projection.model), &mut shown);
    shown
}

#[test]
fn a_leaf_label_prefers_the_name_and_never_repeats_the_value() {
    let shown = leaf_texts(vec![
        leaf(
            "statictext",
            Some("click-status"),
            "click-1",
            Some("tooltip"),
        ),
        leaf("statictext", Some("idle"), "idle", Some("idle")),
    ]);
    assert_eq!(shown, vec!["click-status: click-1", "idle"]);
}

#[test]
fn a_heading_named_by_its_content_keeps_its_tooltip_out_of_its_text() {
    let shown = leaf_texts(vec![leaf(
        "heading",
        Some("Billing"),
        "Billing",
        Some("Opens the billing settings panel"),
    )]);
    assert_eq!(shown, vec!["Billing"]);
}
