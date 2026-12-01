use super::target_spec::TargetSpec;
use crate::{NodeId, view::render::options::Options};

#[derive(Debug, Default, Clone)]
pub struct SnapOptions {
    pub window: Option<u32>,
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub rows: Option<(u32, Option<u32>)>,
    pub root: Option<TargetSpec>,
    pub png: Option<std::path::PathBuf>,
    pub all: bool,
}

impl SnapOptions {
    pub(super) fn render(&self, window: Option<NodeId>, root: Option<NodeId>) -> Options {
        let mut options = Options {
            from: self.from,
            to: self.to,
            rows: self.rows,
            root,
            window,
            ..Options::default()
        };
        if self.all {
            options.chars = None;
            options.row_limit = usize::MAX;
        }
        options
    }
}
