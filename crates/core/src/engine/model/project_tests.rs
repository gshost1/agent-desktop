use crate::engine::model::model_test_support::{SeqIds, app_id, named_node, node};
use crate::engine::model::{ProjectRequest, Projection, WindowSource, project};
use crate::{AppId, BlockKind, Item, NodeKey, RoleWord, WindowKind};

fn single_window(root: &crate::AccessibilityNode, title: &str, ids: &mut SeqIds) -> Projection {
    project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![WindowSource {
                root,
                key: "win-1".to_string(),
                kind: WindowKind::Window,
                title: title.to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        ids,
    )
    .expect("project")
}

#[test]
fn elides_unlabeled_single_child_groups_and_drops_empty_containers() {
    let mut leaf_button = named_node("button", "Save");
    leaf_button.ref_id = Some("e1".to_string());

    let mut inner_group = node("group");
    inner_group.children.push(leaf_button);

    let mut outer_group = node("group");
    outer_group.children.push(inner_group);

    let empty_group = node("group");

    let mut labeled_group = named_node("group", "Actions");
    labeled_group.children.push(named_node("button", "Cancel"));

    let mut list_with_one = node("list");
    list_with_one.children.push(named_node("button", "OnlyRow"));

    let mut root = node("window");
    root.children = vec![outer_group, empty_group, labeled_group, list_with_one];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Main", &mut ids);
    let window = &projection.model.windows[0];
    assert_eq!(window.id, window.body.id);
    assert_eq!(window.body.items.len(), 3);

    assert!(matches!(&window.body.items[0], Item::Control(c) if c.name == "Save"));
    assert!(matches!(
        &window.body.items[1],
        Item::Block(b) if b.kind == BlockKind::Group && b.label.as_deref() == Some("Actions")
    ));
    assert!(matches!(
        &window.body.items[2],
        Item::Block(b) if b.kind == BlockKind::List && b.items.len() == 1
    ));
    assert_eq!(projection.refs.len(), 1);
    assert_eq!(projection.refs[0].1, "e1");
}

#[test]
fn a_controls_actionable_descendants_follow_it_in_a_held_block_it_owns() {
    let mut nested = named_node("button", "Clear");
    nested.ref_id = Some("e2".to_string());

    let mut wrapper = node("group");
    wrapper.children.push(nested);

    let mut field = named_node("textfield", "Search");
    field.ref_id = Some("e1".to_string());
    field.children.push(wrapper);

    let mut root = node("window");
    root.children.push(field);

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Find", &mut ids);
    let items = &projection.model.windows[0].body.items;
    assert_eq!(items.len(), 2);
    assert!(
        matches!(&items[0], Item::Control(c) if c.role == RoleWord::Textbox && c.name == "Search")
    );
    let Item::Control(search) = &items[0] else {
        panic!("the control comes first");
    };
    let Item::Block(held) = &items[1] else {
        panic!("its contents follow as a held block");
    };
    assert_eq!(held.kind, crate::BlockKind::Held { owner: search.id });
    assert_ne!(held.id, search.id);
    assert!(
        matches!(&held.items[..], [Item::Control(c)] if c.role == RoleWord::Button && c.name == "Clear")
    );
    assert_eq!(projection.refs.len(), 2);
}

#[test]
fn resolves_control_names_text_items_visibility_and_options() {
    let mut from_desc = node("button");
    from_desc.identity.description = Some("Close tab".to_string());

    let mut from_child = node("button");
    let mut child_text = node("statictext");
    child_text.identity.value = Some("Nested label".to_string());
    from_child.children.push(child_text);

    let mut hidden_btn = named_node("button", "Secret");
    hidden_btn.presentation.states = vec!["offscreen".to_string(), "disabled".to_string()];

    let mut select = named_node("combobox", "Format");
    select.children = vec![named_node("option", "PDF"), named_node("option", "HTML")];

    let mut text_from_val = node("statictext");
    text_from_val.identity.value = Some("click-1".to_string());
    text_from_val.identity.name = Some("click-status".to_string());

    let mut root = node("window");
    root.children = vec![from_desc, from_child, hidden_btn, select, text_from_val];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Doc", &mut ids);
    let items = &projection.model.windows[0].body.items;
    assert!(matches!(&items[0], Item::Control(c) if c.name == "Close tab" && c.state.visible));
    assert!(matches!(&items[1], Item::Control(c) if c.name == "Nested label"));
    assert!(matches!(
        &items[2],
        Item::Control(c) if c.name == "Secret" && !c.state.visible && c.state.states == vec!["disabled", "offscreen"]
    ));
    assert!(matches!(
        &items[3],
        Item::Control(c)
            if c.role == RoleWord::Select
                && c.state.options == Some(vec!["PDF".to_string(), "HTML".to_string()])
    ));
    assert!(matches!(items.last(), Some(Item::Text(t)) if t.text == "click-status: click-1"));
}

#[test]
fn maps_block_kinds_and_keeps_non_elidable_containers() {
    let roles = [
        ("list", BlockKind::List),
        ("table", BlockKind::Table),
        ("row", BlockKind::Row),
        ("outline", BlockKind::Outline),
        ("toolbar", BlockKind::Toolbar),
        ("tablist", BlockKind::TabGroup),
        ("tabgroup", BlockKind::TabGroup),
        ("menu", BlockKind::Menu),
        ("menubar", BlockKind::Menu),
        ("webarea", BlockKind::WebArea),
    ];
    let mut root = node("window");
    for (role, _) in &roles {
        let mut container = node(role);
        container.children.push(named_node("button", "Item"));
        root.children.push(container);
    }
    let mut custom = named_node("scrollarea", "MainScroll");
    custom.children.push(named_node("button", "Inside"));
    root.children.push(custom);

    let mut landmark = node("navigation");
    landmark.children.push(named_node("link", "Home"));
    root.children.push(landmark);

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Kinds", &mut ids);
    let items = &projection.model.windows[0].body.items;
    assert_eq!(items.len(), roles.len() + 2);
    for ((_, expected), item) in roles.iter().zip(items.iter()) {
        assert!(matches!(item, Item::Block(b) if &b.kind == expected));
    }
    assert!(matches!(
        &items[roles.len()],
        Item::Block(b) if b.kind == BlockKind::Other("scrollarea".to_string())
    ));
    assert!(matches!(
        &items[roles.len() + 1],
        Item::Block(b) if b.kind == BlockKind::Other("navigation".to_string()) && b.label.is_none()
    ));
}

#[test]
fn tracks_first_focused_node_and_ignores_dropped_focused_containers() {
    let mut dropped = node("group");
    dropped.presentation.states = vec!["focused".to_string()];

    let mut first = named_node("textfield", "First");
    first.presentation.states = vec!["focused".to_string()];

    let mut second = named_node("textfield", "Second");
    second.presentation.states = vec!["focused".to_string()];

    let mut root = node("window");
    root.children = vec![dropped, first, second];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Focus", &mut ids);
    let first_id = match &projection.model.windows[0].body.items[0] {
        Item::Control(c) => c.id,
        other => panic!("expected control, got {other:?}"),
    };
    assert_eq!(projection.model.focused, Some(first_id));
}

#[test]
fn builds_stable_keys_and_marks_duplicates_ambiguous() {
    let mut toolbar = named_node("toolbar", "Main");
    toolbar.children = vec![
        named_node("button", "Run"),
        named_node("button", "Run"),
        named_node("button", "Stop"),
    ];

    let mut root = node("window");
    root.children.push(toolbar);

    let mut ids = SeqIds::new();
    let projection = project(
        ProjectRequest {
            app: AppId {
                pid: 7,
                bundle_id: None,
                name: "Builder".to_string(),
                started_ms: 0,
            },
            version: 2,
            windows: vec![WindowSource {
                root: &root,
                key: "dlg-1".to_string(),
                kind: WindowKind::Dialog,
                title: "Build".to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        &mut ids,
    )
    .expect("project");
    let Item::Block(bar) = &projection.model.windows[0].body.items[0] else {
        panic!("expected toolbar block");
    };
    let controls: Vec<_> = bar
        .items
        .iter()
        .map(|item| match item {
            Item::Control(c) => c,
            other => panic!("expected control, got {other:?}"),
        })
        .collect();
    assert_eq!(
        controls[0].stable.key,
        "Builder|dialog:dlg-1|Main|button:Run"
    );
    assert!(controls[0].stable.ambiguous);
    assert!(controls[1].stable.ambiguous);
    assert_eq!(
        controls[2].stable.key,
        "Builder|dialog:dlg-1|Main|button:Stop"
    );
    assert!(!controls[2].stable.ambiguous);
}

#[test]
fn assigns_token_keys_when_retained_and_indexed_path_keys_otherwise() {
    let mut tokenized = named_node("button", "OK");
    tokenized.identity.retained_object = Some("tok-1".to_string());

    let first_plain = named_node("button", "OK");
    let second_plain = named_node("button", "OK");

    let mut root = node("window");
    root.children = vec![tokenized, first_plain, second_plain];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Prompt", &mut ids);
    let win = &projection.model.windows[0];
    assert_eq!(
        ids.key_for(win.id),
        Some(&NodeKey::Path {
            pid: 10,
            path: "window:win-1#0".to_string(),
        })
    );
    let ids_out: Vec<_> = win
        .body
        .items
        .iter()
        .map(|item| match item {
            Item::Control(c) => c.id,
            other => panic!("expected control, got {other:?}"),
        })
        .collect();
    assert_eq!(
        ids.key_for(ids_out[0]),
        Some(&NodeKey::Token {
            pid: 10,
            token: "tok-1".to_string(),
        })
    );
    assert_eq!(
        ids.key_for(ids_out[1]),
        Some(&NodeKey::Path {
            pid: 10,
            path: "window:win-1#0/button:OK#1".to_string(),
        })
    );
    assert_eq!(
        ids.key_for(ids_out[2]),
        Some(&NodeKey::Path {
            pid: 10,
            path: "window:win-1#0/button:OK#2".to_string(),
        })
    );
}

#[test]
fn projects_menubar_with_top_level_items_only() {
    let mut file_item = named_node("menuitem", "File");
    file_item.children.push(named_node("menuitem", "Save"));
    let edit_item = named_node("menuitem", "Edit");

    let mut bar = node("menubar");
    bar.children = vec![file_item, edit_item];

    let root = node("window");
    let mut ids = SeqIds::new();
    let projection = project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![WindowSource {
                root: &root,
                key: "doc-1".to_string(),
                kind: WindowKind::Window,
                title: "Doc".to_string(),
                on_screen: true,
            }],
            menubar: Some(&bar),
            truncated: None,
        },
        &mut ids,
    )
    .expect("project");
    let menubar = projection.model.menubar.expect("menubar projected");
    assert_eq!(menubar.kind, BlockKind::Menu);
    assert_eq!(menubar.items.len(), 2);
    assert!(
        matches!(&menubar.items[0], Item::Control(c) if c.name == "File" && c.state.options.is_none())
    );
    assert!(matches!(&menubar.items[1], Item::Control(c) if c.name == "Edit"));
}
