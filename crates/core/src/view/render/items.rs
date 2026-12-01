use crate::{Block, BlockKind, Control, Item, RoleWord, TextItem};

use super::body::held_by;

pub(super) fn is_collection(block: &Block) -> bool {
    matches!(
        block.kind,
        BlockKind::Table | BlockKind::List | BlockKind::Outline
    )
}

pub(super) fn direct_outline(item: &Item) -> Option<&Block> {
    match item {
        Item::Block(block) if block.kind == BlockKind::Outline => Some(block),
        _ => None,
    }
}

pub(super) fn is_form_control(control: &Control) -> bool {
    matches!(
        control.role,
        RoleWord::Textbox
            | RoleWord::Select
            | RoleWord::Checkbox
            | RoleWord::Radio
            | RoleWord::Switch
            | RoleWord::Slider
            | RoleWord::Stepper
    )
}

pub(super) fn without_repeated_labels<'a>(
    items: &'a [Item],
    title: &'a str,
) -> impl Iterator<Item = &'a Item> {
    let mut items = items
        .iter()
        .enumerate()
        .filter_map(move |(index, item)| {
            let visible = match index.checked_sub(1).and_then(|index| items.get(index)) {
                Some(Item::Control(control)) if !control.state.visible => {
                    held_by(item, control.id).is_none()
                }
                _ => true,
            };
            (visible && prints(item, title)).then_some(item)
        })
        .peekable();
    let mut previous = None;
    std::iter::from_fn(move || {
        while let Some(item) = items.next() {
            let duplicate = match item {
                Item::Text(text) => {
                    same_name(previous, text) || same_name(items.peek().copied(), text)
                }
                _ => false,
            };
            previous = Some(item);
            if !duplicate {
                return Some(item);
            }
        }
        None
    })
}

pub(super) fn prints(item: &Item, title: &str) -> bool {
    match item {
        Item::Control(control) => control.state.visible,
        Item::Text(text) => {
            let text = text.text.trim();
            !text.is_empty() && text != title.trim()
        }
        Item::Block(_) => true,
    }
}

fn same_name(item: Option<&Item>, text: &TextItem) -> bool {
    matches!(item, Some(Item::Control(control)) if control.name == text.text)
}
