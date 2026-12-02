use super::window_read::WindowRead;
use crate::Deadline;
use crate::engine::identity::node_table::NodeTable;

pub(super) struct WindowPoll<'a, 'p> {
    pub(super) selection: WindowRead<'a>,
    pub(super) deadline: Deadline,
    pub(super) probe_table: &'p mut NodeTable,
}

impl<'a, 'p> WindowPoll<'a, 'p> {
    pub(super) fn new(
        selection: WindowRead<'a>,
        deadline: Deadline,
        probe_table: &'p mut NodeTable,
    ) -> Self {
        Self {
            selection,
            deadline,
            probe_table,
        }
    }
}
