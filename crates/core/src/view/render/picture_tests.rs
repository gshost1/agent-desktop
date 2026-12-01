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

pub(super) fn control(id: u64, name: String) -> Item {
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

pub(super) fn text(id: u64, value: &str) -> Item {
    Item::Text(TextItem {
        id: NodeId(id),
        text: value.into(),
    })
}

pub(super) fn textbox(id: u64, name: String) -> Item {
    let mut item = control(id, name);
    if let Item::Control(control) = &mut item {
        control.role = RoleWord::Textbox;
    }
    item
}

pub(super) fn model(items: Vec<Item>) -> AppModel {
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
fn review_adjacent_controls_share_a_line_across_form_runs() {
    let mut link = control(2, "Help".into());
    if let Item::Control(control) = &mut link {
        control.role = RoleWord::Link;
    }
    let model = model(vec![link, textbox(3, "Email".into()), text(4, "required")]);
    let (output, _) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    assert!(
        output.contains("\n[e1 link Help] [e2 textbox Email] · required\n"),
        "{output}"
    );
}

#[test]
fn review_wrapped_form_text_requires_a_form_control_on_its_line() {
    let model = model(vec![
        textbox(2, "a".repeat(25)),
        text(3, &"b".repeat(40)),
        text(4, &"c".repeat(40)),
        control(5, "Next".into()),
    ]);
    let (output, _) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    assert!(
        output.contains(&format!(
            " · {}\n{}\n[e2 button Next]\n",
            "b".repeat(40),
            "c".repeat(40)
        )),
        "{output}"
    );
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
        control(3, "Next".repeat(10)),
        text(4, "End"),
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
fn duplicate_labels_use_adjacent_printable_items_in_the_same_block() {
    let model = model(vec![
        control(2, "Previous".into()),
        text(3, "Previous"),
        text(4, "Next"),
        control(5, "Next".into()),
        text(6, "Across"),
        Item::Block(Block {
            id: NodeId(7),
            kind: BlockKind::Toolbar,
            label: None,
            items: vec![control(8, "Across".into())],
            rows_below: None,
        }),
    ]);
    let (output, refs) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    assert!(output.contains(
        "\n[e1 button Previous] [e2 button Next]\nAcross\ntoolbar: [e3 button Across]\n"
    ));
    assert_eq!(refs.0.len(), 3);
}

#[test]
fn packing_checks_page_text_width_and_printed_line_width() {
    let forty = "a".repeat(40);
    let brackets = "[".repeat(30);
    let forty_one = "b".repeat(41);
    let control_name = "]".repeat(28);
    let model = model(vec![Item::Block(Block {
        id: NodeId(9),
        kind: BlockKind::Toolbar,
        label: None,
        items: vec![
            text(2, &forty),
            text(3, &brackets),
            text(4, "ok"),
            text(5, "wrap"),
            textbox(6, "Find".into()),
            text(7, &forty_one),
            control(8, control_name),
            control(9, "Last".into()),
        ],
        rows_below: None,
    })]);
    let (output, _) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    let lines: Vec<_> = output.lines().collect();
    assert_eq!(lines[1], "toolbar:");
    assert_eq!(lines[2], format!("  {forty}"));
    assert_eq!(lines[3], format!("  {}", "\\[".repeat(30)));
    assert_eq!(lines[4], "  ok · wrap · [e1 textbox Find]");
    assert_eq!(lines[5], format!("  {forty_one}"));
    assert_eq!(lines[6], format!("  [e2 button {}]", "\\]".repeat(28)));
    assert_eq!(lines[7], "  [e3 button Last]");
}

#[test]
fn held_items_pack_under_the_owner_in_full_and_root_views() {
    let model = model(vec![
        control(2, "Owner".into()),
        Item::Block(Block {
            id: NodeId(3),
            kind: BlockKind::Held { owner: NodeId(2) },
            label: None,
            items: vec![
                text(4, "Message"),
                textbox(5, "Child".into()),
                text(6, "Child"),
                control(7, "Other".into()),
            ],
            rows_below: None,
        }),
        control(8, "Outside".into()),
    ]);
    for root in [None, Some(NodeId(2))] {
        let (output, refs) = render(
            &model,
            &mut MemorySessionState::new(),
            &[],
            Options {
                root,
                ..Options::default()
            },
        );
        assert!(
            output.contains(
                "\n[e1 button Owner]\n  Message · [e2 textbox Child] [e3 button Other]\n"
            )
        );
        assert_eq!(refs.0.len(), if root.is_some() { 3 } else { 4 });
    }
}

#[test]
fn text_next_to_buttons_keeps_its_own_line() {
    let mut model = model(vec![text(2, "Body")]);
    let mut alert = model.windows[0].clone();
    alert.id = NodeId(3);
    alert.title.clear();
    alert.kind = WindowKind::Alert;
    alert.body.items = vec![text(4, "Try [again]?"), control(5, "Retry".into())];
    model.windows.push(alert);
    let (output, _) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    assert!(output.contains("\nalert:\n  Try \\[again\\]?\n  [e1 button Retry]\nBody\n"));
}

#[test]
fn structural_text_after_a_block_header_needs_no_line_start_escape() {
    let first = format!("#{}", "a".repeat(33));
    let second = "b".repeat(34);
    let third = "c".repeat(15);
    let model = model(vec![Item::Block(Block {
        id: NodeId(2),
        kind: BlockKind::Group,
        label: Some("footer".into()),
        items: vec![text(3, &first), text(4, &second), textbox(5, third.clone())],
        rows_below: None,
    })]);
    let (output, _) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options::default(),
    );
    assert_eq!(
        output.lines().nth(1).unwrap(),
        format!("footer: {first} · {second} · [e1 textbox {third}]")
    );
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
    assert!(
        output.contains(
            "2 items:\n- [e1 button Owner]\n  [e2 button Child]\n- [e3 button Next row]\n"
        )
    );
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
    assert!(output.contains("\n- [e1 button Next row]"));
    assert!(!output.contains("Owner"));
    assert!(!output.contains("Child"));
    assert_eq!(refs.0.len(), 1);
    assert_eq!(session.next_number(), RefNumber(2));
}
