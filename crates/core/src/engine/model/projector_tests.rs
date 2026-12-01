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
