use crate::{AppModel, Block, BlockKind, Item, MemorySessionState, NodeId, RoleWord, WindowKind};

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
    assert!(output.contains("\n4 items:\n- Parent\n  - Child\n    - Grandchild\n- Peer\n"));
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

#[test]
fn review_wide_form_control_does_not_qualify_adjacent_items_for_a_run() {
    let output = output(
        &model(vec![
            text(2, "Mode"),
            control(3, "Edit".into()),
            textbox(4, "a".repeat(28)),
            text(5, "After"),
        ]),
        Options::default(),
    );
    assert!(output.contains("\nMode\n[e1 button Edit]\n"), "{output}");
}

#[test]
fn review_form_text_does_not_pack_with_a_preceding_link() {
    let mut help = control(2, "Help".into());
    if let Item::Control(control) = &mut help {
        control.role = RoleWord::Link;
    }
    let output = output(
        &model(vec![help, text(3, "Email:"), textbox(4, "X".into())]),
        Options::default(),
    );
    assert!(
        output.contains("\n[e1 link Help]\nEmail: · [e2 textbox X]\n"),
        "{output}"
    );
}

#[test]
fn review_form_text_measures_escaped_brackets() {
    let output = output(
        &model(vec![
            text(2, &format!("[{}]", "a".repeat(37))),
            textbox(3, "X".into()),
        ]),
        Options::default(),
    );
    assert!(
        output.contains(&format!("\n\\[{}\\]\n[e1 textbox X]\n", "a".repeat(37))),
        "{output}"
    );
}

#[test]
fn review_window_root_can_find_a_visible_control_in_its_sheet() {
    let mut model = with_modal(model(vec![]), vec![control(21, "Save".into())]);
    model.windows[1].kind = WindowKind::Sheet;
    let mut other = model.windows[0].clone();
    other.id = NodeId(30);
    other.body.id = other.id;
    other.body.items = vec![control(31, "Other".into())];
    model.windows.push(other);
    let options = Options {
        window: Some(NodeId(1)),
        root: Some(NodeId(21)),
        ..Options::default()
    };
    super::validate_root(&model, options).unwrap();
    assert!(output(&model, options).contains("\n[e1 button Save]\n"));
    let error = super::validate_root(
        &model,
        Options {
            root: Some(NodeId(31)),
            ..options
        },
    )
    .unwrap_err();
    assert_eq!(error.code, "stale_ref");
}

#[test]
fn review_clipped_line_in_a_line_window_offers_an_unlimited_view() {
    let output = output(
        &model(vec![text(2, "First"), text(3, &"a".repeat(35))]),
        Options {
            from: Some(2),
            to: Some(2),
            chars: Some(20),
            ..Options::default()
        },
    );
    assert!(
        output.ends_with("cut: 1 line; more: deskref snap --all\n"),
        "{output}"
    );
}

#[test]
fn review_outline_window_reaches_nested_rows_past_the_default_cap() {
    let children = (1..=15).map(|i| text(20 + i, &i.to_string())).collect();
    let items = vec![text(2, "A"), block(11, BlockKind::Outline, children)];
    let model = model(vec![block(10, BlockKind::Outline, items)]);
    let rows = Some((13, None));
    let default = Options::default();
    let selected = output(&model, Options { rows, ..default });
    let tail = "\n- A\n  - 12\n  - 13\n  - 14\n  - 15\n";
    assert!(selected.contains(tail), "{selected}");
    let cut = "  - 11\n… 4 more items (16 in all): deskref snap --rows 13-";
    assert!(output(&model, default).contains(cut));
}

#[test]
fn review_outline_with_only_nested_rows_counts_its_bullets() {
    let nested = block(11, BlockKind::Outline, vec![text(2, "a"), text(3, "b")]);
    let model = model(vec![block(10, BlockKind::Outline, vec![nested])]);
    let view = output(&model, Options::default());
    assert!(view.contains("\n2 items:\n  - a\n  - b\n"));
}

#[test]
fn review_direct_nested_outline_belongs_to_the_preceding_row() {
    let model = model(vec![block(
        10,
        BlockKind::Outline,
        vec![
            text(2, "A"),
            block(11, BlockKind::Outline, vec![text(3, "a1")]),
            text(4, "B"),
        ],
    )]);
    let selected = output(
        &model,
        Options {
            rows: Some((3, Some(3))),
            ..Options::default()
        },
    );
    assert!(
        selected.contains(
            "\n3 items:\n… 2 items before these (3 in all): deskref snap --rows 1-\n- B\n"
        ),
        "{selected}"
    );
    assert!(!selected.contains("a1"), "{selected}");
    let all = output(&model, Options::default());
    assert!(all.contains("\n3 items:\n- A\n  - a1\n- B\n"), "{all}");
}
