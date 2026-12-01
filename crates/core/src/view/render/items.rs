use crate::{Item, TextItem};

use super::body::held_by;

pub(super) fn without_repeated_labels(items: &[Item]) -> impl Iterator<Item = &Item> {
    let mut items = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let visible = match index.checked_sub(1).and_then(|index| items.get(index)) {
                Some(Item::Control(control)) if !control.state.visible => {
                    held_by(item, control.id).is_none()
                }
                _ => true,
            };
            (visible && prints(item)).then_some(item)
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

fn prints(item: &Item) -> bool {
    match item {
        Item::Control(control) => control.state.visible,
        Item::Text(text) => !text.text.trim().is_empty(),
        Item::Block(_) => true,
    }
}

fn same_name(item: Option<&Item>, text: &TextItem) -> bool {
    matches!(item, Some(Item::Control(control)) if control.name == text.text)
}
