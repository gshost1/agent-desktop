use crate::engine::model::item_walk::item_id;
use crate::engine::model::model_test_support::{
    SeededRng, app_model, block_item, control_item, text_item, window_model,
};
use crate::engine::model::{apply, check_order, diff, settle_window_order};
use crate::{AppModel, Block, BlockKind, Item, NodeId, RoleWord, WindowKind, WindowModel};

const ROLES: [RoleWord; 6] = [
    RoleWord::Button,
    RoleWord::Textbox,
    RoleWord::Checkbox,
    RoleWord::Select,
    RoleWord::Tab,
    RoleWord::Menuitem,
];

const BLOCK_KINDS: [BlockKind; 6] = [
    BlockKind::Group,
    BlockKind::List,
    BlockKind::Toolbar,
    BlockKind::Row,
    BlockKind::Menu,
    BlockKind::Held { owner: NodeId(1) },
];

const WINDOW_KINDS: [WindowKind; 5] = [
    WindowKind::Window,
    WindowKind::Sheet,
    WindowKind::Dialog,
    WindowKind::Alert,
    WindowKind::Menu,
];

const STATES: [&str; 5] = ["checked", "disabled", "expanded", "focused", "selected"];

fn random_item(rng: &mut SeededRng, next_id: &mut u64, depth: usize) -> Item {
    let id = *next_id;
    *next_id += 1;
    let kind = if depth >= 2 {
        rng.range(2)
    } else {
        rng.range(3)
    };
    match kind {
        0 => text_item(id, &format!("txt-{}", rng.range(12))),
        1 => {
            let role = ROLES[rng.range(ROLES.len())];
            let mut item = control_item(id, role, &format!("c-{}", rng.range(12)));
            if let Item::Control(ref mut control) = item {
                if rng.coin() {
                    control.value = Some(format!("v-{}", rng.range(8)));
                }
                for state in STATES {
                    if rng.range(4) == 0 {
                        control.state.states.push(state.to_string());
                    }
                }
                control.state.states.sort();
                control.state.visible = rng.range(5) != 0;
            }
            item
        }
        _ => {
            let count = rng.range(4);
            let mut items = Vec::with_capacity(count);
            for _ in 0..count {
                items.push(random_item(rng, next_id, depth + 1));
            }
            let bkind = BLOCK_KINDS[rng.range(BLOCK_KINDS.len())].clone();
            let label = rng.coin().then(|| format!("lbl-{}", rng.range(6)));
            block_item(id, bkind, label.as_deref(), items)
        }
    }
}

fn random_window(rng: &mut SeededRng, next_id: &mut u64) -> WindowModel {
    let id = *next_id;
    *next_id += 1;
    let count = rng.range(5);
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        items.push(random_item(rng, next_id, 0));
    }
    let mut win = window_model(id, &format!("Win-{}", rng.range(10)), items);
    win.kind = WINDOW_KINDS[rng.range(WINDOW_KINDS.len())];
    win.on_screen = rng.range(4) != 0;
    win
}

fn collect_ids(items: &[Item], out: &mut Vec<NodeId>) {
    for item in items {
        out.push(item_id(item));
        if let Item::Block(block) = item {
            collect_ids(&block.items, out);
        }
    }
}

fn all_model_ids(model: &AppModel) -> Vec<NodeId> {
    let mut ids = Vec::new();
    for window in &model.windows {
        ids.push(window.id);
        collect_ids(&window.body.items, &mut ids);
    }
    ids
}

fn collect_block_ids(items: &[Item], out: &mut Vec<NodeId>) {
    for item in items {
        if let Item::Block(block) = item {
            out.push(block.id);
            collect_block_ids(&block.items, out);
        }
    }
}

fn all_container_ids(model: &AppModel) -> Vec<NodeId> {
    let mut ids = Vec::new();
    for window in &model.windows {
        ids.push(window.id);
        collect_block_ids(&window.body.items, &mut ids);
    }
    ids
}

fn find_block_mut(items: &mut [Item], target: NodeId) -> Option<&mut Block> {
    for item in items {
        if let Item::Block(block) = item {
            if block.id == target {
                return Some(block);
            }
            if let Some(found) = find_block_mut(&mut block.items, target) {
                return Some(found);
            }
        }
    }
    None
}

fn container_mut(model: &mut AppModel, target: NodeId) -> Option<&mut Block> {
    for window in &mut model.windows {
        if window.id == target {
            return Some(&mut window.body);
        }
        if let Some(found) = find_block_mut(&mut window.body.items, target) {
            return Some(found);
        }
    }
    None
}

fn contains_id(item: &Item, target: NodeId) -> bool {
    item_id(item) == target
        || matches!(item, Item::Block(b) if b.items.iter().any(|child| contains_id(child, target)))
}

fn mutate_item(rng: &mut SeededRng, item: &mut Item) {
    match item {
        Item::Text(text) => {
            text.text = format!("txt-{}", rng.range(20));
        }
        Item::Control(control) => match rng.range(5) {
            0 => control.name = format!("c-{}", rng.range(20)),
            1 => {
                control.value = rng.coin().then(|| format!("v-{}", rng.range(20)));
            }
            2 => {
                control.state.states.clear();
                for state in STATES {
                    if rng.range(3) == 0 {
                        control.state.states.push(state.to_string());
                    }
                }
                control.state.states.sort();
            }
            3 => {
                control.role = ROLES[rng.range(ROLES.len())];
                control.state.visible = rng.coin();
            }
            _ => {
                control.rebound = rng.coin();
                control.stable.ambiguous = rng.coin();
            }
        },
        Item::Block(block) => {
            block.kind = BLOCK_KINDS[rng.range(BLOCK_KINDS.len())].clone();
            block.label = rng.coin().then(|| format!("lbl-{}", rng.range(10)));
            block.rows_below = rng.coin().then(|| (rng.range(20) + 1) as u32);
        }
    }
}

fn apply_random_mutation(rng: &mut SeededRng, model: &mut AppModel, next_id: &mut u64) {
    let containers = all_container_ids(model);
    if containers.is_empty() {
        model.windows.insert(0, random_window(rng, next_id));
        return;
    }
    match rng.range(10) {
        0 => {
            let target = containers[rng.range(containers.len())];
            if let Some(block) = container_mut(model, target) {
                let pos = rng.range(block.items.len() + 1);
                let item = random_item(rng, next_id, 1);
                block.items.insert(pos, item);
            }
        }
        1 => {
            let target = containers[rng.range(containers.len())];
            if let Some(block) = container_mut(model, target)
                && !block.items.is_empty()
            {
                let idx = rng.range(block.items.len());
                block.items.remove(idx);
            }
        }
        2 => {
            let src = containers[rng.range(containers.len())];
            let dst = containers[rng.range(containers.len())];
            let taken = container_mut(model, src).and_then(|block| {
                if block.items.is_empty() {
                    None
                } else {
                    let idx = rng.range(block.items.len());
                    Some(block.items.remove(idx))
                }
            });
            if let Some(item) = taken {
                if contains_id(&item, dst) {
                    if let Some(block) = container_mut(model, src) {
                        block.items.push(item);
                    }
                } else if let Some(block) = container_mut(model, dst) {
                    let pos = rng.range(block.items.len() + 1);
                    block.items.insert(pos, item);
                }
            }
        }
        3 => {
            let target = containers[rng.range(containers.len())];
            if let Some(block) = container_mut(model, target)
                && block.items.len() >= 2
            {
                for i in (1..block.items.len()).rev() {
                    let j = rng.range(i + 1);
                    block.items.swap(i, j);
                }
            }
        }
        4 | 5 => {
            let target = containers[rng.range(containers.len())];
            if let Some(block) = container_mut(model, target) {
                if !block.items.is_empty() {
                    let idx = rng.range(block.items.len());
                    mutate_item(rng, &mut block.items[idx]);
                }
            }
        }
        6 => {
            let target = containers[rng.range(containers.len())];
            if let Some(block) = container_mut(model, target)
                && !block.items.is_empty()
            {
                let idx = rng.range(block.items.len());
                let taken = block.items.remove(idx);
                if let Item::Block(inner) = taken {
                    let mut pos = idx;
                    for child in inner.items {
                        block.items.insert(pos, child);
                        pos += 1;
                    }
                } else {
                    let id = *next_id;
                    *next_id += 1;
                    block
                        .items
                        .insert(idx, block_item(id, BlockKind::Group, None, vec![taken]));
                }
            }
        }
        7 => {
            if rng.coin() && model.windows.len() < 4 {
                model.windows.insert(0, random_window(rng, next_id));
            } else if model.windows.len() > 1 {
                let idx = rng.range(model.windows.len());
                model.windows.remove(idx);
            }
        }
        8 => {
            let idx = rng.range(model.windows.len());
            let win = &mut model.windows[idx];
            win.title = format!("Title-{}", rng.range(20));
            win.kind = WINDOW_KINDS[rng.range(WINDOW_KINDS.len())];
            win.on_screen = rng.coin();
        }
        _ => {
            let target = containers[rng.range(containers.len())];
            if let Some(block) = container_mut(model, target)
                && !block.items.is_empty()
            {
                let idx = rng.range(block.items.len());
                let id = item_id(&block.items[idx]).0;
                block.items[idx] = match &block.items[idx] {
                    Item::Control(_) => {
                        block_item(id, BlockKind::Group, Some("Flipped"), Vec::new())
                    }
                    _ => control_item(id, RoleWord::Button, "Flipped"),
                };
            }
        }
    }
}

fn tie_held_items(items: &mut [Item]) {
    for index in 0..items.len() {
        let previous = index
            .checked_sub(1)
            .and_then(|before| match &items[before] {
                Item::Control(control) => Some(control.id),
                _ => None,
            });
        if let Item::Block(block) = &mut items[index] {
            if matches!(block.kind, BlockKind::Held { .. }) {
                block.kind = previous.map_or(BlockKind::Group, |owner| BlockKind::Held { owner });
            }
            tie_held_items(&mut block.items);
        }
    }
}

/// A held block follows the control that owns it, as the projector emits it.
fn tie_held_owners(model: &mut AppModel) {
    for window in &mut model.windows {
        tie_held_items(&mut window.body.items);
    }
}

#[test]
fn seeded_property_round_trip_determinism_and_net_rule() {
    let mut rng = SeededRng::new(0x5eed_cafe_1234_5678);
    let mut next_id = 1u64;

    for case in 0..600 {
        let win_count = 1 + rng.range(3);
        let mut windows = Vec::with_capacity(win_count);
        for _ in 0..win_count {
            windows.push(random_window(&mut rng, &mut next_id));
        }
        let mut m1 = app_model(1, windows);
        tie_held_owners(&mut m1);
        let ids1 = all_model_ids(&m1);
        if rng.coin() && !ids1.is_empty() {
            m1.focused = Some(ids1[rng.range(ids1.len())]);
        }

        let mut m2 = m1.clone();
        m2.version = 2;
        let mutations = 1 + rng.range(10);
        for _ in 0..mutations {
            apply_random_mutation(&mut rng, &mut m2, &mut next_id);
        }
        tie_held_owners(&mut m2);
        settle_window_order(&m1, &mut m2);
        let ids2 = all_model_ids(&m2);
        m2.focused = if rng.coin() && !ids2.is_empty() {
            Some(ids2[rng.range(ids2.len())])
        } else {
            None
        };

        let records = diff(&m1, &m2);
        let again = diff(&m1, &m2);
        assert_eq!(records, again, "case {case}: diff must be deterministic");
        check_order(&m1, &records)
            .unwrap_or_else(|err| panic!("case {case}: check_order failed: {err}"));
        let rebuilt = apply(&m1, &records, m2.version)
            .unwrap_or_else(|err| panic!("case {case}: apply failed: {err}\nrecords={records:#?}"));
        assert_eq!(rebuilt, m2, "case {case}: apply(m1, diff(m1, m2)) != m2");
    }
}
