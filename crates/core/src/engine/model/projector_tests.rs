use crate::engine::identity::node_table::NodeTable;
use crate::engine::identity::salt::COUNTER_MASK;
use crate::engine::model::model_test_support::{SeqIds, app_id, named_node, node};
use crate::engine::model::{ProjectRequest, Projection, WindowSource, project};
use crate::{BlockKind, Item, NodeKey, WindowKind};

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
fn window_rename_keeps_ids_and_path_segments_escape_delimiters() {
    let mut root = node("window");
    root.children = vec![named_node("button", "a/b:c#0"), named_node("button", "a")];

    let mut ids = SeqIds::new();
    let first = single_window(&root, "Untitled", &mut ids);
    let second = single_window(&root, "Saved.txt", &mut ids);
    assert_eq!(first.model.windows[0].id, second.model.windows[0].id);
    assert_eq!(
        first.model.windows[0].body.items,
        second.model.windows[0].body.items
    );

    let Item::Control(btn) = &first.model.windows[0].body.items[0] else {
        panic!("expected control");
    };
    assert_eq!(
        ids.key_for(btn.id),
        Some(&NodeKey::Path {
            pid: 10,
            path: "window:win-1#0/button:a%2Fb%3Ac%230#0".to_string(),
        })
    );
}

#[test]
fn named_empty_container_stays_block_and_interactive_listbox_projects_as_block() {
    let empty_list = named_node("list", "EmptyFiles");
    let mut listbox = named_node("listbox", "Choices");
    listbox.children = vec![named_node("option", "One"), named_node("option", "Two")];

    let mut root = node("window");
    root.children = vec![empty_list, listbox];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Containers", &mut ids);
    let items = &projection.model.windows[0].body.items;
    assert_eq!(items.len(), 2);
    assert!(matches!(
        &items[0],
        Item::Block(b)
            if b.kind == BlockKind::List
                && b.label.as_deref() == Some("EmptyFiles")
                && b.items.is_empty()
    ));
    assert!(matches!(
        &items[1],
        Item::Block(b)
            if b.kind == BlockKind::List
                && b.label.as_deref() == Some("Choices")
                && b.items.len() == 2
    ));
}

#[test]
fn projector_mints_fresh_id_when_assigner_returns_an_already_claimed_id() {
    let mut first = named_node("button", "A");
    first.identity.retained_object = Some("shared-tok".to_string());
    let mut second = named_node("button", "B");
    second.identity.retained_object = Some("shared-tok".to_string());

    let mut root = node("window");
    root.children = vec![first, second];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Dup", &mut ids);
    let items = &projection.model.windows[0].body.items;
    assert_eq!(items.len(), 2);
    let (Item::Control(a), Item::Control(b)) = (&items[0], &items[1]) else {
        panic!("expected two controls");
    };
    assert_ne!(a.id, b.id);
}

#[test]
fn two_document_windows_with_distinct_keys_keep_distinct_stable_keys() {
    let mut first_root = node("window");
    first_root.children = vec![named_node("button", "Save")];
    let mut second_root = node("window");
    second_root.children = vec![named_node("button", "Save")];

    let mut ids = SeqIds::new();
    let projection = project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![
                WindowSource {
                    root: &first_root,
                    key: "win-1".to_string(),
                    kind: WindowKind::Window,
                    title: "Doc 1".to_string(),
                    on_screen: true,
                },
                WindowSource {
                    root: &second_root,
                    key: "win-2".to_string(),
                    kind: WindowKind::Window,
                    title: "Doc 2".to_string(),
                    on_screen: true,
                },
            ],
            menubar: None,
            truncated: None,
        },
        &mut ids,
    )
    .expect("project");

    let Item::Control(first) = &projection.model.windows[0].body.items[0] else {
        panic!("expected control");
    };
    let Item::Control(second) = &projection.model.windows[1].body.items[0] else {
        panic!("expected control");
    };
    assert_ne!(first.stable.key, second.stable.key);
    assert!(!first.stable.ambiguous);
    assert!(!second.stable.ambiguous);
}

#[test]
fn projection_records_non_empty_control_descriptions() {
    let mut described = named_node("button", "Save");
    described.identity.description = Some("Saves the current file".to_string());
    let mut blank = named_node("button", "Cancel");
    blank.identity.description = Some("   ".to_string());

    let mut root = node("window");
    root.children = vec![described, blank];

    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Desc", &mut ids);
    let Item::Control(save) = &projection.model.windows[0].body.items[0] else {
        panic!("expected control");
    };
    assert_eq!(
        projection.descriptions,
        vec![(save.id, "Saves the current file".to_string())]
    );
}

#[test]
fn project_returns_error_when_node_table_counter_is_exhausted() {
    let text = serde_json::json!({
        "salt": 5,
        "next": COUNTER_MASK,
        "entries": []
    })
    .to_string();
    let mut table: NodeTable = serde_json::from_str(&text).unwrap();
    let mut root = node("window");
    root.children = vec![named_node("button", "One"), named_node("button", "Two")];

    let result = project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![WindowSource {
                root: &root,
                key: "win-1".to_string(),
                kind: WindowKind::Window,
                title: "Full".to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        &mut table,
    );
    assert!(result.is_err());
}

#[test]
fn list_projects_rows_below_from_children_count_and_none_when_unknown() {
    let mut known_list = named_node("list", "Known");
    known_list.children_count = Some(50);
    known_list.children = (0..10)
        .map(|i| named_node("text", &format!("Row {i}")))
        .collect();

    let mut unknown_list = named_node("list", "Unknown");
    unknown_list.children_count = None;
    unknown_list.children = (0..10)
        .map(|i| named_node("text", &format!("Item {i}")))
        .collect();

    let mut root = node("window");
    root.children = vec![known_list, unknown_list];

    let mut ids = SeqIds::new();
    let projection = project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![WindowSource {
                root: &root,
                key: "win-1".to_string(),
                kind: WindowKind::Window,
                title: "Lists".to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        &mut ids,
    )
    .expect("project");

    let items = &projection.model.windows[0].body.items;
    assert_eq!(items.len(), 2);
    let Item::Block(known) = &items[0] else {
        panic!("expected known list block");
    };
    assert_eq!(known.kind, BlockKind::List);
    assert_eq!(known.rows_below, Some(40));

    let Item::Block(unknown) = &items[1] else {
        panic!("expected unknown list block");
    };
    assert_eq!(unknown.kind, BlockKind::List);
    assert_eq!(unknown.rows_below, None);
}

#[test]
fn an_interactive_list_with_unread_rows_stays_a_block_with_rows_below() {
    let mut listbox = named_node("listbox", "Files");
    listbox.ref_id = Some("@e1".to_string());
    listbox.children_count = Some(200);
    let mut root = node("window");
    root.children = vec![listbox];
    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Unread", &mut ids);
    let Item::Block(block) = &projection.model.windows[0].body.items[0] else {
        panic!("an unread listbox must stay a block");
    };
    assert_eq!(block.kind, BlockKind::List);
    assert_eq!(block.rows_below, Some(200));
}

#[test]
fn a_secure_field_shows_only_the_mask_whatever_the_platform_hands_over() {
    let password = "hunter2-correct-horse";
    let mut field = named_node("textfield", "Password");
    field.ref_id = Some("@e1".to_string());
    field.identity.value = Some(password.to_string());
    field.presentation.states = vec![crate::tree::state::SECURE.to_string()];
    let mut empty = named_node("textfield", "Confirm");
    empty.ref_id = Some("@e2".to_string());
    empty.identity.value = Some(String::new());
    empty.presentation.states = vec![crate::tree::state::SECURE.to_string()];
    let mut unnamed = node("textfield");
    unnamed.identity.value = Some(password.to_string());
    unnamed.presentation.states = vec![crate::tree::state::SECURE.to_string()];
    let mut root = node("window");
    root.children = vec![field, empty, unnamed];
    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Login", &mut ids);
    let json = serde_json::to_string(&projection.model).unwrap();
    assert!(!json.contains(password));
    let values: Vec<Option<String>> = projection.model.windows[0]
        .body
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Control(control) => Some(control.value.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        values,
        vec![
            Some(crate::tree::state::SECURE_VALUE_MASK.to_string()),
            None,
            Some(crate::tree::state::SECURE_VALUE_MASK.to_string()),
        ]
    );
}

#[test]
fn a_secure_field_never_puts_its_text_into_names_keys_or_descriptions() {
    let password = "hunter2-correct-horse";
    let mut field = node("textfield");
    field.ref_id = Some("@e1".to_string());
    field.identity.name = Some(password.to_string());
    field.identity.description = Some(password.to_string());
    field.identity.value = Some(password.to_string());
    field.presentation.states = vec![crate::tree::state::SECURE.to_string()];
    let mut echo = named_node("statictext", password);
    echo.identity.value = Some(password.to_string());
    field.children = vec![echo];
    let mut root = node("window");
    root.children = vec![field];
    let mut ids = SeqIds::new();
    let projection = single_window(&root, "Login", &mut ids);
    let model = serde_json::to_string(&projection.model).unwrap();
    assert!(!model.contains(password), "{model}");
    assert!(
        projection
            .descriptions
            .iter()
            .all(|(_, description)| !description.contains(password))
    );
}

#[test]
fn a_held_block_keeps_its_id_when_an_unrelated_twin_is_inserted_before_its_owner() {
    let held_block_id = |with_twin: bool, ids: &mut SeqIds| {
        let mut nested = named_node("button", "Clear");
        nested.ref_id = Some("e2".to_string());
        nested.identity.retained_object = Some("axtok1:clear".to_string());
        let mut field = named_node("textfield", "Search");
        field.ref_id = Some("e1".to_string());
        field.identity.retained_object = Some("axtok1:search".to_string());
        field.children.push(nested);
        let mut root = node("window");
        if with_twin {
            let mut twin = named_node("textfield", "Search");
            twin.identity.retained_object = Some("axtok1:twin".to_string());
            root.children.push(twin);
        }
        root.children.push(field);
        let projection = single_window(&root, "Find", ids);
        projection.model.windows[0]
            .body
            .items
            .iter()
            .find_map(|item| match item {
                Item::Block(block) if matches!(block.kind, BlockKind::Held { .. }) => {
                    Some(block.id)
                }
                _ => None,
            })
            .expect("a held block")
    };
    let mut ids = SeqIds::new();
    let first = held_block_id(false, &mut ids);
    let second = held_block_id(true, &mut ids);
    assert_eq!(first, second);
}
