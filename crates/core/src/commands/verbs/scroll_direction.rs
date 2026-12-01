use super::target_spec::TargetSpec;

/// What `scroll` moves: the window's main area, the block with a label (`down in "<label>"`), or control T into view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScrollDirection {
    Down,
    Up,
    DownIn(String),
    UpIn(String),
    Into(TargetSpec),
}
