use crate::{AppModel, Block, BlockKind, Item, MemorySessionState, NodeId, WindowKind};

use super::{
    Options, render,
    tests::{control, model, text, textbox},
};

fn output(model: &AppModel, options: Options) -> String {
    render(model, &mut MemorySessionState::new(), &[], options).0
}

fn block(id: u64, kind: BlockKind, items: Vec<Item>) -> Item {
    Item::Block(Block {
        id: NodeId(id),
        kind,
        label: None,
        items,
        rows_below: None,
    })
}

fn with_modal(mut model: AppModel, items: Vec<Item>) -> AppModel {
    let mut modal = model.windows[0].clone();
    modal.id = NodeId(20);
    modal.kind = WindowKind::Dialog;
    modal.title = "Prompt".into();
    modal.body.id = modal.id;
    modal.body.items = items;
    model.windows.push(modal);
    model
}

#[test]
fn modal_lines_count_toward_the_footer() {
    let model = with_modal(model(vec![text(2, "Body")]), vec![text(21, "Message")]);
    let output = output(&model, Options::default());
    assert!(
        output.ends_with("dialog \"Prompt\": Message\nBody\n-- 2 lines, 30 chars, all shown\n")
    );
}

#[test]
fn modal_lines_use_the_same_line_window_as_the_body() {
    let model = with_modal(model(vec![text(2, "Body")]), vec![text(21, "Message")]);
    let modal = output(
        &model,
        Options {
            to: Some(1),
            ..Options::default()
        },
    );
    assert!(modal.contains("\ndialog \"Prompt\": Message\n-- 1 line, 25 chars;"));
    assert!(modal.contains("deskref snap --from 2"));
    let body = output(
        &model,
        Options {
            from: Some(2),
            ..Options::default()
        },
    );
    assert!(body.ends_with("\nBody\n-- 1 line, 5 chars, all shown\n"));
}

#[test]
fn modal_lines_share_the_body_budget_and_its_cut_marker() {
    let model = with_modal(
        model(vec![text(2, "Body")]),
        vec![text(21, &"m".repeat(110))],
    );
    let output = output(
        &model,
        Options {
            chars: Some(20),
            ..Options::default()
        },
    );
    assert!(output.contains(
        "\ndialog \"Prompt\":\n  mmmmmmmmmmmmmmmm…\n… 1 more line: deskref snap --all\n"
    ));
    assert!(!output.contains("\nBody\n"));
    assert!(output.contains("-- 3 lines,"));
}

#[test]
fn list_rows_and_cut_markers_align_with_their_header() {
    let model = model(vec![block(
        10,
        BlockKind::List,
        vec![text(2, "First"), text(3, "Second"), text(4, "Third")],
    )]);
    let output = output(
        &model,
        Options {
            rows: Some((2, Some(2))),
            ..Options::default()
        },
    );
    assert!(output.contains(
        "\n3 items:\n… 1 item before these (3 in all): deskref snap --rows 1-\n- Second\n… 1 more item (3 in all): deskref snap --rows 3-\n"
    ));
}

#[test]
fn nested_outline_rows_add_no_count_header() {
    let model = model(vec![block(
        10,
        BlockKind::Outline,
        vec![
            block(
                11,
                BlockKind::Row,
                vec![
                    text(2, "Parent"),
                    block(
                        12,
                        BlockKind::Outline,
                        vec![
                            text(3, "Child"),
                            block(13, BlockKind::Outline, vec![text(4, "Grandchild")]),
                        ],
                    ),
                ],
            ),
            text(5, "Peer"),
        ],
    )]);
    let output = output(&model, Options::default());
    assert_eq!(output.matches("items:").count(), 1);
    assert!(output.contains("\n2 items:\n- Parent\n  - Child\n    - Grandchild\n- Peer\n"));
}

#[test]
fn a_forty_character_item_stays_uncut_next_to_paragraphs() {
    let forty = "é".repeat(40);
    let forty_one = "p".repeat(41);
    let model = model(vec![
        text(2, "Label"),
        text(3, &forty),
        text(4, &forty_one),
        text(5, &forty_one),
        text(6, &forty_one),
        text(7, &forty_one),
    ]);
    let output = output(&model, Options::default());
    assert!(output.contains(&format!("\nLabel\n{forty}\n{}…\n", "p".repeat(35))));
}

#[test]
fn a_label_joins_its_textbox_with_a_middle_dot() {
    let output = output(
        &model(vec![text(2, "Work address"), textbox(3, "Email".into())]),
        Options::default(),
    );
    assert!(output.contains("\nWork address · [e1 textbox Email]\n"));
}

#[test]
fn a_control_of_forty_one_printed_characters_stays_alone() {
    let at_limit = format!("{}[", "a".repeat(26));
    let over_limit = format!("{}[", "b".repeat(27));
    let output = output(
        &model(vec![
            control(2, at_limit),
            control(3, "Next".into()),
            control(4, over_limit),
            control(5, "Last".into()),
        ]),
        Options::default(),
    );
    let lines: Vec<_> = output.lines().skip(1).collect();
    assert_eq!(
        lines[0],
        format!("[e1 button {}\\[] [e2 button Next]", "a".repeat(26))
    );
    assert_eq!(lines[1].chars().count(), 41);
    assert_eq!(lines[1], format!("[e3 button {}\\[]", "b".repeat(27)));
    assert_eq!(lines[2], "[e4 button Last]");
}

#[test]
fn whitespace_only_control_names_print_the_role_alone() {
    let output = output(
        &model(vec![control(2, " \t\n\u{a0}".into())]),
        Options::default(),
    );
    assert!(output.contains("\n[e1 button]\n"));
}

#[test]
fn an_overlong_line_is_clipped_even_after_the_budget_has_cut_a_line() {
    let model = model(vec![
        text(
            2,
            &format!("{}\n{}\n{}", "a".repeat(15), "b".repeat(15), "c".repeat(41)),
        ),
        control(3, "Cut".into()),
    ]);
    let (output, refs) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options {
            chars: Some(20),
            ..Options::default()
        },
    );
    assert!(output.contains(&format!(
        "\n{}\n… 2 more lines: deskref snap --all\n{}…\n",
        "a".repeat(15),
        "c".repeat(18),
    )));
    assert!(refs.0.is_empty());
}

#[test]
fn clipping_keeps_an_ellipsis_when_a_prefix_fills_the_line() {
    let model = model(vec![block(
        10,
        BlockKind::List,
        vec![control(2, "Cut".into())],
    )]);
    let (output, refs) = render(
        &model,
        &mut MemorySessionState::new(),
        &[],
        Options {
            chars: Some(3),
            ..Options::default()
        },
    );
    assert!(output.contains("\n1…\n-…\n"));
    assert!(refs.0.is_empty());
}

#[test]
fn window_title_echoes_are_suppressed_only_under_their_own_header() {
    let model = with_modal(
        model(vec![
            text(2, " Fixture "),
            text(3, "Fixture"),
            text(4, "Prompt"),
            block(
                10,
                BlockKind::List,
                vec![text(5, "Fixture"), text(6, "Item")],
            ),
            control(7, "Fixture".into()),
        ]),
        vec![text(21, "\tPrompt "), text(22, "Fixture")],
    );
    let output = output(&model, Options::default());
    assert_eq!(output.matches("Fixture").count(), 3);
    assert!(
        output.contains(
            "\ndialog \"Prompt\": Fixture\nPrompt\n1 item:\n- Item\n[e1 button Fixture]\n"
        )
    );
}
