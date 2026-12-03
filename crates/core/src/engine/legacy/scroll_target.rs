use super::{action_for, app_state::LegacyAppState};
use crate::actions::capability::{SCROLL, contains};
use crate::tree::state::{HIDDEN, has_state};
use crate::{AppModel, Block, BlockKind, EngineError, Item, NodeId, Rect, RefEntry};

pub(super) struct ScrollDispatch<'a> {
    pub(super) entry: &'a RefEntry,
    pub(super) window: bool,
}

/// The block kinds that scroll their content: collections, web areas, and the platform's scroll areas and
/// regions. Both a labelled scroll target and the window's main scroll area are chosen from these; the main area
/// counts a scroll area or region only when it scrolls itself, since a landmark region's bounds are its whole
/// content and its first child is no scroll target.
pub(super) fn is_scrollable_block(kind: &BlockKind) -> bool {
    match kind {
        BlockKind::List | BlockKind::Table | BlockKind::Outline | BlockKind::WebArea => true,
        BlockKind::Other(role) => matches!(role.as_str(), "region" | "scrollarea"),
        _ => false,
    }
}

pub(super) fn main_area(
    model: &AppModel,
    state: &LegacyAppState,
    window: NodeId,
) -> Result<NodeId, EngineError> {
    let mut areas = ScrollAreas::default();
    if let Some(window) = model
        .windows
        .iter()
        .find(|candidate| candidate.id == window)
    {
        visit(&window.body, state, &mut areas);
    }
    areas
        .largest
        .map(|(_, target)| target)
        .or(areas.first_scroll_ref)
        .ok_or_else(|| action_for::unsupported("Window has no scrollable area"))
}

#[derive(Default)]
struct ScrollAreas {
    largest: Option<(f64, NodeId)>,
    first_scroll_ref: Option<NodeId>,
}

#[derive(Default)]
struct VisibleContent {
    bounds: Option<Rect>,
    first_ref: Option<NodeId>,
}

impl VisibleContent {
    fn include(&mut self, other: Self) {
        self.first_ref = self.first_ref.or(other.first_ref);
        self.bounds = match (self.bounds, other.bounds) {
            (Some(a), Some(b)) => {
                let x = a.x.min(b.x);
                let y = a.y.min(b.y);
                Some(Rect {
                    x,
                    y,
                    width: (a.x + a.width).max(b.x + b.width) - x,
                    height: (a.y + a.height).max(b.y + b.height) - y,
                })
            }
            (a, b) => a.or(b),
        };
    }
}

fn visit(block: &Block, state: &LegacyAppState, areas: &mut ScrollAreas) -> VisibleContent {
    let entry = state.entry(block.id);
    if entry.is_some_and(|entry| has_state(&entry.capabilities.states, HIDDEN)) {
        return VisibleContent::default();
    }
    let own_bounds = entry.and_then(bounds);
    let own_scroll = scroll_ref(block.id, entry, areas);
    let mut content = VisibleContent::default();
    for item in &block.items {
        let child = match item {
            Item::Block(child) => visit(child, state, areas),
            Item::Control(control) if control.state.visible => {
                let entry = state.entry(control.id);
                scroll_ref(control.id, entry, areas);
                VisibleContent {
                    bounds: entry.and_then(bounds),
                    first_ref: entry.map(|_| control.id),
                }
            }
            _ => continue,
        };
        content.include(child);
    }
    content.bounds = own_bounds.or(content.bounds);
    content.first_ref = own_scroll.or(content.first_ref);
    if is_scrollable_block(&block.kind)
        && (!matches!(block.kind, BlockKind::Other(_)) || own_scroll.is_some())
        && let Some(target) = content.first_ref
    {
        let area = content.bounds.map_or(0.0, |rect| rect.width * rect.height);
        if areas.largest.is_none_or(|(largest, _)| area > largest) {
            areas.largest = Some((area, target));
        }
    }
    content
}

fn scroll_ref(id: NodeId, entry: Option<&RefEntry>, areas: &mut ScrollAreas) -> Option<NodeId> {
    let target = entry
        .filter(|entry| contains(&entry.capabilities.available_actions, SCROLL))
        .map(|_| id);
    areas.first_scroll_ref = areas.first_scroll_ref.or(target);
    target
}

fn bounds(entry: &RefEntry) -> Option<Rect> {
    entry.geometry.bounds?.validate().ok()
}
