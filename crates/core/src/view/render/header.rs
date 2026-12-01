use std::fmt::Write;

use crate::{AppModel, Block, Item, NodeId, WindowKind, WindowModel};

use super::{literal, options::Options};

pub(super) fn window(model: &AppModel, options: Options) -> Option<(usize, &WindowModel)> {
    if let Some(id) = options.window {
        return model
            .windows
            .iter()
            .enumerate()
            .find(|(_, window)| window.id == id);
    }
    let mut windows = model
        .windows
        .iter()
        .enumerate()
        .filter(|(_, window)| window.on_screen);
    options
        .root
        .and_then(|id| {
            windows
                .clone()
                .find(|(_, window)| contains(&window.body, id))
        })
        .or_else(|| {
            model.focused.and_then(|id| {
                windows.clone().find(|(_, window)| {
                    window.kind == WindowKind::Window && contains(&window.body, id)
                })
            })
        })
        .or_else(|| {
            windows
                .clone()
                .find(|(_, window)| window.kind == WindowKind::Window)
        })
        .or_else(|| windows.next())
}

pub(super) fn print(
    model: &AppModel,
    window: Option<(usize, &WindowModel)>,
    notes: &[String],
) -> String {
    let mut out = format!(
        "app {}",
        literal::quote(&literal::plain_label(&model.app.name))
    );
    if let Some((position, window)) = window {
        let title = literal::plain_label(&window.title);
        let title = if title.is_empty() {
            "(untitled)".into()
        } else {
            literal::quote(&title)
        };
        let _ = write!(out, " window {title}");
        if model.windows.len() > 1 {
            let _ = write!(out, " · window {} of {}", position + 1, model.windows.len());
        }
    }
    out.push('\n');
    if let Some(menubar) = &model.menubar {
        let titles: Vec<_> = menubar
            .items
            .iter()
            .filter_map(menu_title)
            .map(literal::label)
            .filter(|title| !title.is_empty() && title != "Apple" && title != "")
            .collect();
        if !titles.is_empty() {
            let _ = writeln!(out, "menubar: {}", titles.join(" · "));
        }
    }
    out.push_str(&render_notes(notes));
    out
}

pub(crate) fn render_notes(notes: &[String]) -> String {
    if notes.is_empty() {
        String::new()
    } else {
        let notes: Vec<_> = notes
            .iter()
            .map(|note| literal::brackets(&literal::one_line(note)))
            .collect();
        format!("notes: {}\n", notes.join(" · "))
    }
}

fn contains(block: &Block, id: NodeId) -> bool {
    block.items.iter().any(|item| match item {
        Item::Block(block) => contains(block, id),
        Item::Control(control) => control.id == id && control.state.visible,
        Item::Text(text) => text.id == id,
    })
}

fn menu_title(item: &Item) -> Option<&str> {
    match item {
        Item::Text(text) => Some(&text.text),
        Item::Control(control) if control.state.visible => Some(&control.name),
        Item::Block(block) => block.label.as_deref(),
        Item::Control(_) => None,
    }
}
