use super::*;
use crate::engine::id_assigner::IdAssigner;
use crate::engine::node_key::NodeKey;
use crate::{
    AppId, Block, BlockKind, Control, ControlState, Item, RoleWord, StableKey, WindowKind,
    WindowModel,
};

fn key(text: &str) -> NodeKey {
    NodeKey::Path {
        pid: 1,
        path: text.to_string(),
    }
}

fn control(
    table: &mut NodeTable,
    path: &str,
    role: RoleWord,
    stable: &str,
    ambiguous: bool,
) -> Control {
    Control {
        id: table.assign(&key(path)).unwrap(),
        stable: StableKey {
            key: stable.to_string(),
            ambiguous,
        },
        role,
        name: stable.to_string(),
        value: None,
        state: ControlState {
            states: vec![],
            options: None,
            actions: vec![],
            visible: true,
        },
        rebound: false,
    }
}

fn model(table: &mut NodeTable, items: Vec<Item>, focused: Option<NodeId>) -> AppModel {
    let window = table.assign(&key("window")).unwrap();
    let body = table.assign(&key("body")).unwrap();
    AppModel {
        app: AppId {
            pid: 1,
            bundle_id: None,
            name: "app".to_string(),
            started_ms: 0,
        },
        version: 1,
        windows: vec![WindowModel {
            id: window,
            kind: WindowKind::Window,
            title: "w".to_string(),
            on_screen: true,
            body: Block {
                id: body,
                kind: BlockKind::Group,
                label: None,
                items,
                rows_below: None,
            },
        }],
        menubar: None,
        focused,
        truncated: None,
    }
}

fn first_control(model: &AppModel) -> &Control {
    match &model.windows[0].body.items[0] {
        Item::Control(control) => control,
        other => panic!("expected a control, got {other:?}"),
    }
}

fn pair(
    role_new: RoleWord,
    old_key: &str,
    new_key: &str,
) -> (AppModel, AppModel, NodeTable, NodeId) {
    let mut table = NodeTable::with_salt(3);
    let old = control(&mut table, "old", RoleWord::Button, old_key, false);
    let old_id = old.id;
    let previous = model(&mut table, vec![Item::Control(old)], None);
    let new = control(&mut table, "new", role_new, new_key, false);
    let mut current = model(&mut table, vec![Item::Control(new)], None);
    current.windows[0].id = previous.windows[0].id;
    (previous, current, table, old_id)
}

#[test]
fn a_unique_match_keeps_the_old_id() {
    let (previous, mut current, mut table, old_id) = pair(RoleWord::Button, "Save", "Save");
    let new_id = first_control(&current).id;
    assert_eq!(rebind(&previous, &mut current, &mut table).len(), 1);
    let rebound = first_control(&current);
    assert_eq!(rebound.id, old_id);
    assert!(rebound.rebound);
    assert!(!table.knows(new_id));
    assert_eq!(table.lookup(&key("new")), Some(old_id));
    assert!(table.lookup(&key("old")).is_none());
    let returning = table.assign(&key("old")).unwrap();
    assert_ne!(returning, old_id);
}

#[test]
fn a_different_role_does_not_rebind() {
    let (previous, mut current, mut table, _) = pair(RoleWord::Link, "Save", "Save");
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
    assert!(!first_control(&current).rebound);
}

#[test]
fn a_different_stable_key_does_not_rebind() {
    let (previous, mut current, mut table, _) = pair(RoleWord::Button, "Save", "Other");
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn a_different_parent_does_not_rebind() {
    let mut table = NodeTable::with_salt(3);
    let old = control(&mut table, "old", RoleWord::Button, "Save", false);
    let previous = model(&mut table, vec![Item::Control(old)], None);
    let new = control(&mut table, "new", RoleWord::Button, "Save", false);
    let nested = Block {
        id: table.assign(&key("nested")).unwrap(),
        kind: BlockKind::Group,
        label: None,
        items: vec![Item::Control(new)],
        rows_below: None,
    };
    let mut current = model(&mut table, vec![Item::Block(nested)], None);
    current.windows[0].id = previous.windows[0].id;
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn an_ambiguous_old_key_does_not_rebind() {
    let mut table = NodeTable::with_salt(3);
    let old = control(&mut table, "old", RoleWord::Button, "Save", true);
    let previous = model(&mut table, vec![Item::Control(old)], None);
    let new = control(&mut table, "new", RoleWord::Button, "Save", false);
    let mut current = model(&mut table, vec![Item::Control(new)], None);
    current.windows[0].id = previous.windows[0].id;
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn an_ambiguous_new_key_does_not_rebind() {
    let mut table = NodeTable::with_salt(3);
    let old = control(&mut table, "old", RoleWord::Button, "Save", false);
    let previous = model(&mut table, vec![Item::Control(old)], None);
    let new = control(&mut table, "new", RoleWord::Button, "Save", true);
    let mut current = model(&mut table, vec![Item::Control(new)], None);
    current.windows[0].id = previous.windows[0].id;
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn truncated_models_do_not_rebind() {
    let (mut previous, mut current, mut table, _) = pair(RoleWord::Button, "Save", "Save");
    previous.truncated = Some(crate::Truncation {
        nodes_read: 10,
        reason: "budget".to_string(),
    });
    assert!(rebind(&previous, &mut current, &mut table).is_empty());

    previous.truncated = None;
    current.truncated = Some(crate::Truncation {
        nodes_read: 10,
        reason: "budget".to_string(),
    });
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn rebind_projection_rewrites_refs_to_rebound_ids() {
    let (previous, current, mut table, old_id) = pair(RoleWord::Button, "Save", "Save");
    let fresh_id = first_control(&current).id;
    let mut projection = Projection {
        model: current,
        refs: vec![(fresh_id, "e1".to_string())],
        descriptions: vec![(fresh_id, "Saves the document".to_string())],
    };
    let renames = rebind_projection(&previous, &mut projection, &mut table);
    assert_eq!(renames.get(&fresh_id), Some(&old_id));
    assert_eq!(projection.refs, vec![(old_id, "e1".to_string())]);
    assert_eq!(
        projection.descriptions,
        vec![(old_id, "Saves the document".to_string())]
    );
}

#[test]
fn two_candidates_do_not_rebind() {
    let mut table = NodeTable::with_salt(3);
    let a = control(&mut table, "a", RoleWord::Button, "Save", false);
    let b = control(&mut table, "b", RoleWord::Button, "Save", false);
    let previous = model(&mut table, vec![Item::Control(a), Item::Control(b)], None);
    let new = control(&mut table, "new", RoleWord::Button, "Save", false);
    let mut current = model(&mut table, vec![Item::Control(new)], None);
    current.windows[0].id = previous.windows[0].id;
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn two_successors_do_not_rebind() {
    let mut table = NodeTable::with_salt(3);
    let old = control(&mut table, "old", RoleWord::Button, "Save", false);
    let previous = model(&mut table, vec![Item::Control(old)], None);
    let one = control(&mut table, "one", RoleWord::Button, "Save", false);
    let two = control(&mut table, "two", RoleWord::Button, "Save", false);
    let mut current = model(
        &mut table,
        vec![Item::Control(one), Item::Control(two)],
        None,
    );
    current.windows[0].id = previous.windows[0].id;
    assert!(rebind(&previous, &mut current, &mut table).is_empty());
}

#[test]
fn focus_follows_the_rebound_id() {
    let mut table = NodeTable::with_salt(3);
    let old = control(&mut table, "old", RoleWord::Button, "Save", false);
    let old_id = old.id;
    let previous = model(&mut table, vec![Item::Control(old)], Some(old_id));
    let new = control(&mut table, "new", RoleWord::Button, "Save", false);
    let new_id = new.id;
    let mut current = model(&mut table, vec![Item::Control(new)], Some(new_id));
    current.windows[0].id = previous.windows[0].id;
    assert_eq!(rebind(&previous, &mut current, &mut table).len(), 1);
    assert_eq!(current.focused, Some(old_id));
}

#[test]
fn a_rebound_control_takes_its_held_block_along() {
    let (previous, mut current, mut table, old_id) = pair(RoleWord::Button, "Save", "Save");
    let new_id = first_control(&current).id;
    let held_id = table.assign(&key("held")).unwrap();
    current.windows[0].body.items.push(Item::Block(Block {
        id: held_id,
        kind: BlockKind::Held { owner: new_id },
        label: None,
        items: Vec::new(),
        rows_below: None,
    }));
    assert_eq!(rebind(&previous, &mut current, &mut table).len(), 1);
    let Item::Block(held) = &current.windows[0].body.items[1] else {
        panic!("the held block follows its owner");
    };
    assert_eq!(held.kind, BlockKind::Held { owner: old_id });
}

fn held(table: &mut NodeTable, path: &str, owner: NodeId, items: Vec<Item>) -> Item {
    Item::Block(Block {
        id: table.assign(&key(path)).unwrap(),
        kind: BlockKind::Held { owner },
        label: None,
        items,
        rows_below: None,
    })
}

#[test]
fn a_rebound_holder_keeps_its_held_block_id_and_its_contents_rebind_too() {
    let mut table = NodeTable::with_salt(3);
    let old_field = control(&mut table, "field-old", RoleWord::Textbox, "Search", false);
    let old_clear = control(&mut table, "clear-old", RoleWord::Button, "Clear", false);
    let (old_field_id, old_clear_id) = (old_field.id, old_clear.id);
    let old_held = held(
        &mut table,
        "held-old",
        old_field_id,
        vec![Item::Control(old_clear)],
    );
    let Item::Block(old_block) = &old_held else {
        unreachable!()
    };
    let old_held_id = old_block.id;
    let previous = model(&mut table, vec![Item::Control(old_field), old_held], None);

    let new_field = control(&mut table, "field-new", RoleWord::Textbox, "Search", false);
    let new_clear = control(&mut table, "clear-new", RoleWord::Button, "Clear", false);
    let new_held = held(
        &mut table,
        "held-new",
        new_field.id,
        vec![Item::Control(new_clear)],
    );
    let mut current = model(&mut table, vec![Item::Control(new_field), new_held], None);
    current.windows[0].id = previous.windows[0].id;
    current.windows[0].body.id = previous.windows[0].body.id;

    rebind(&previous, &mut current, &mut table);
    let items = &current.windows[0].body.items;
    let (Item::Control(field), Item::Block(block)) = (&items[0], &items[1]) else {
        panic!("control then held block");
    };
    assert_eq!(field.id, old_field_id);
    assert_eq!(block.id, old_held_id);
    assert_eq!(
        block.kind,
        BlockKind::Held {
            owner: old_field_id
        }
    );
    assert!(matches!(&block.items[..], [Item::Control(clear)] if clear.id == old_clear_id));
}
