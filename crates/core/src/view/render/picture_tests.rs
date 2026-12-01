use crate::{
    AppId, AppModel, Block, BlockKind, Control, ControlState, Item, MemorySessionState, NodeId,
    RefNumber, RoleWord, SessionState, StableKey, TextItem, WindowKind, WindowModel,
};

use super::{Options, render};

fn app() -> AppId {
    AppId {
        pid: 41,
        bundle_id: None,
        name: "Editor".into(),
        started_ms: 1,
    }
}

fn control(id: u64, name: String) -> Item {
    Item::Control(Control {
        id: NodeId(id),
        stable: StableKey {
            key: format!("button:{id}"),
            ambiguous: false,
        },
        role: RoleWord::Button,
        name,
        value: None,
        state: ControlState {
            states: vec![],
            options: None,
            actions: vec![],
            visible: true,
        },
        rebound: false,
    })
}

fn text(id: u64, value: &str) -> Item {
    Item::Text(TextItem {
        id: NodeId(id),
        text: value.into(),
    })
}

fn model(items: Vec<Item>) -> AppModel {
    AppModel {
        app: app(),
        version: 3,
        windows: vec![WindowModel {
            id: NodeId(1),
            kind: WindowKind::Window,
            title: "Fixture".into(),
            on_screen: true,
            body: Block {
                id: NodeId(1),
                kind: BlockKind::Group,
                label: None,
                items,
                rows_below: None,
            },
        }],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

#[test]
fn view_packing_uses_the_real_reference_width_without_numbering_the_cut_control() {
    let mut session = MemorySessionState::new();
    for id in 100..108 {
        session.number(&crate::RefOwner {
            app: app(),
            id: NodeId(id),
        });
    }
    let model = model(vec![control(2, "a".repeat(42)), control(3, "b".repeat(43))]);
    let (first, refs) = render(
        &model,
        &mut session,
        &[],
        Options {
            to: Some(1),
            ..Options::default()
        },
    );
    assert!(first.contains(&format!("[e9 button {}]\n", "a".repeat(42))));
    assert!(!first.contains("e10"));
    assert_eq!(refs.0.len(), 1);
    assert_eq!(session.next_number(), RefNumber(10));
    let (second, _) = render(
        &model,
        &mut session,
        &[],
        Options {
            from: Some(2),
            ..Options::default()
        },
    );
    assert!(second.contains(&format!("[e10 button {}]\n", "b".repeat(43))));
}

#[test]
fn view_clips_a_long_line_at_the_character_budget_without_splitting_an_escape() {
    let mut session = MemorySessionState::new();
    let model = model(vec![
        text(2, "abc[defghijklmnop"),
        control(3, "Next".into()),
    ]);
    let (output, refs) = render(
        &model,
        &mut session,
        &[],
        Options {
            chars: Some(6),
            ..Options::default()
        },
    );
    assert!(output.contains("\nabc…\n"));
    assert!(output.contains("… 1 more line: deskref snap --all"));
    assert!(refs.0.is_empty());
    assert_eq!(session.next_number(), RefNumber(1));
}

#[test]
fn view_never_numbers_off_screen_controls_or_menubar_titles() {
    let mut session = MemorySessionState::new();
    let mut model = model(vec![control(2, "Shown".into())]);
    let Item::Control(mut hidden) = control(3, "Hidden".into()) else {
        panic!()
    };
    hidden.state.visible = false;
    model.windows[0].body.items.insert(0, Item::Control(hidden));
    let mut another = model.windows[0].clone();
    another.id = NodeId(90);
    another.on_screen = false;
    another.body.items = vec![control(4, "Other window".into())];
    model.windows.push(another);
    model.menubar = Some(Block {
        id: NodeId(80),
        kind: BlockKind::Menu,
        label: None,
        items: vec![control(5, "File".into())],
        rows_below: None,
    });
    let (output, refs) = render(&model, &mut session, &[], Options::default());
    assert!(output.contains("menubar: File\n[e1 button Shown]"));
    assert_eq!(refs.0.len(), 1);
    assert_eq!(session.next_number(), RefNumber(2));
}

#[test]
fn a_held_block_is_part_of_its_owning_row_and_does_not_number_when_cut() {
    let model = model(vec![Item::Block(Block {
        id: NodeId(10),
        kind: BlockKind::List,
        label: None,
        items: vec![
            control(2, "Owner".into()),
            Item::Block(Block {
                id: NodeId(11),
                kind: BlockKind::Held { owner: NodeId(2) },
                label: Some("Not shown".into()),
                items: vec![control(3, "Child".into())],
                rows_below: None,
            }),
            control(4, "Next row".into()),
        ],
        rows_below: None,
    })]);
    let (output, _) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    assert!(output.contains(
        "2 items:\n  - [e1 button Owner]\n    [e2 button Child]\n  - [e3 button Next row]\n"
    ));
    let mut session = MemorySessionState::new();
    let (output, refs) = render(
        &model,
        &mut session,
        &[],
        Options {
            rows: Some((2, None)),
            ..Options::default()
        },
    );
    assert!(output.contains("  - [e1 button Next row]"));
    assert!(!output.contains("Owner"));
    assert!(!output.contains("Child"));
    assert_eq!(refs.0.len(), 1);
    assert_eq!(session.next_number(), RefNumber(2));
}
