use super::{read, search};
use crate::actions::capability::EXPAND;
use crate::adapter::minimal_accessibility_node;
use crate::engine::legacy::legacy_home::LegacyHome;
use crate::engine::legacy::{
    fake_adapter::{FakeAdapter, button},
    legacy_engine::LegacyEngine,
};
use crate::tree::state::{EXPANDED, HIDDEN};
use crate::{
    AppId, AppModel, Block, BlockKind, Control, ControlState, Deadline, Engine, Item, NodeId,
    RoleWord, StableKey, TextItem, WindowKind, WindowModel,
};

fn control_item(id: u64, role: RoleWord, name: &str, visible: bool) -> Item {
    Item::Control(Control {
        id: NodeId(id),
        role,
        name: name.into(),
        stable: StableKey {
            key: name.into(),
            ambiguous: false,
        },
        value: None,
        state: ControlState {
            states: Vec::new(),
            options: None,
            actions: Vec::new(),
            visible,
        },
        rebound: false,
    })
}

fn block(id: u64, kind: BlockKind, items: Vec<Item>) -> Block {
    Block {
        id: NodeId(id),
        kind,
        label: None,
        items,
        rows_below: None,
    }
}

fn text_item(id: u64, text: &str) -> Item {
    Item::Text(TextItem {
        id: NodeId(id),
        text: text.into(),
    })
}

fn held_model() -> AppModel {
    let inner = block(
        6,
        BlockKind::Held { owner: NodeId(5) },
        vec![
            control_item(8, RoleWord::Link, "Hidden match", false),
            text_item(9, "Nested text"),
        ],
    );
    let outer = block(
        4,
        BlockKind::Held { owner: NodeId(3) },
        vec![
            text_item(7, "Held text"),
            control_item(5, RoleWord::Button, "Inner", true),
            Item::Block(inner),
        ],
    );
    let group = block(
        2,
        BlockKind::Group,
        vec![
            control_item(3, RoleWord::Button, "Outer", true),
            Item::Block(outer),
            control_item(10, RoleWord::Button, "Standalone", true),
        ],
    );
    AppModel {
        app: AppId {
            pid: 42,
            started_ms: 1,
            name: "Fixture".into(),
            bundle_id: None,
        },
        version: 1,
        windows: vec![WindowModel {
            id: NodeId(1),
            kind: WindowKind::Window,
            title: "Window".into(),
            on_screen: true,
            body: block(1, BlockKind::Group, vec![Item::Block(group)]),
        }],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

#[test]
fn scoped_read_includes_a_controls_held_items_and_nested_held_blocks() {
    let model = held_model();
    assert_eq!(
        read(&model, Some(NodeId(3))).unwrap(),
        "Outer\nHeld text\nInner\nHidden match\nNested text",
    );
    assert_eq!(
        read(&model, Some(NodeId(5))).unwrap(),
        "Inner\nHidden match\nNested text",
    );
}

#[test]
fn scoped_read_of_a_control_without_held_items_still_returns_only_that_control() {
    assert_eq!(read(&held_model(), Some(NodeId(10))).unwrap(), "Standalone",);
}

#[test]
fn search_reports_the_container_chain_and_nearest_held_owner_for_a_hidden_hit() {
    let model = held_model();
    let hits = search(&model, "match", None);
    let [hit] = hits.as_slice() else {
        panic!("expected one match");
    };
    assert_eq!(hit.id, Some(NodeId(8)));
    assert_eq!(hit.path, [NodeId(1), NodeId(2), NodeId(4), NodeId(6)]);
    assert_eq!(hit.expander, Some(NodeId(5)));
    assert!(!hit.visible);

    let visible = search(&model, "nested text", None);
    assert_eq!(visible[0].path, hit.path);
    assert!(visible[0].visible);
    assert_eq!(visible[0].expander, None);
}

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
    let hits = engine.search(&app, "MATCH", None, &deadline).unwrap().hits;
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
    let hits = engine.search(&app, "match", None, &deadline).unwrap().hits;
    assert_eq!(hits[0].expander, None);
}

#[test]
fn search_uses_scan_evidence_without_committing_unread_rows() {
    let _home = crate::engine::legacy::legacy_home::LegacyHome::new();
    let engine = crate::engine::legacy::legacy_engine::LegacyEngine::new(
        crate::engine::legacy::fake_adapter::FakeAdapter::new(),
    );
    let deadline = crate::Deadline::after(5_000).unwrap();
    let app = engine.apps(&deadline).unwrap().remove(0);
    let mut root = crate::engine::legacy::fake_adapter::tree("Ready", "axtok1:run");
    let mut table = crate::adapter::minimal_accessibility_node("table", "Files");
    let mut row = crate::adapter::minimal_accessibility_node("row", "");
    row.identity.name = None;
    let mut cell = crate::adapter::minimal_accessibility_node("cell", "");
    cell.identity.name = None;
    let mut control = crate::engine::legacy::fake_adapter::button("axtok1:row-hit");
    control.identity.name = Some("needle in a row".into());
    cell.children = vec![control];
    row.children = vec![cell];
    let mut other_row = crate::adapter::minimal_accessibility_node("row", "");
    other_row.identity.name = None;
    let mut other_cell = crate::adapter::minimal_accessibility_node("cell", "");
    other_cell.identity.name = None;
    let mut other_control = crate::engine::legacy::fake_adapter::button("axtok1:row-other");
    other_control.identity.name = Some("unrelated row".into());
    other_cell.children = vec![other_control];
    other_row.children = vec![other_cell];
    table.children = std::iter::once(row)
        .chain(std::iter::repeat_n(other_row, 10))
        .collect();
    root.children[0].children.push(table);
    engine
        .adapter
        .trees
        .lock()
        .unwrap()
        .insert("w-1".into(), root);
    let before = engine.model(&app, None, &deadline).unwrap();

    let out = engine.search(&app, "needle", None, &deadline).unwrap();

    assert!(!out.hits.is_empty());
    assert!(out.truncated.is_none());
    let latest = engine
        .with_state(&app, deadline, |_, state, _| {
            Ok(state.history.latest().cloned().unwrap())
        })
        .unwrap();
    assert_eq!(latest, before);
}
