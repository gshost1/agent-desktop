use super::target_spec::TargetSpec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScrollDirection {
    Down,
    Up,
    Into(TargetSpec),
}
