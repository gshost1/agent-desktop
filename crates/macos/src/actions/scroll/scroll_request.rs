use agent_desktop_core::{Deadline, Direction, InteractionPolicy};

use crate::tree::AXElement;

pub(crate) struct ScrollRequest<'a> {
    pub(crate) element: &'a AXElement,
    pub(crate) direction: &'a Direction,
    pub(crate) amount: u32,
    pub(crate) policy: InteractionPolicy,
    pub(crate) deadline: Deadline,
    pub(crate) window_scroll: bool,
}
