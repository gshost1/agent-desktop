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
