use crate::{Item, RoleWord, TextItem};

use super::{body::held_by, literal, pack::ITEM_WIDTH};

pub(super) fn is_form_item(item: &Item) -> bool {
    match item {
        Item::Control(control) => control.role == RoleWord::Button || is_form_control(item),
        Item::Text(text) => {
            literal::width(&text.text) <= ITEM_WIDTH && !text.text.contains(['\r', '\n'])
        }
        Item::Block(_) => false,
    }
}

pub(super) fn is_form_control(item: &Item) -> bool {
    matches!(
        item,
        Item::Control(control)
            if matches!(
                control.role,
                RoleWord::Textbox
                    | RoleWord::Select
                    | RoleWord::Checkbox
                    | RoleWord::Radio
                    | RoleWord::Switch
                    | RoleWord::Slider
                    | RoleWord::Stepper
            )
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
