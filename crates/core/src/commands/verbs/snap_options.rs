use super::target_spec::TargetSpec;

#[derive(Debug, Default, Clone)]
pub struct SnapOptions {
    pub window: Option<u32>,
    pub from: Option<u64>,
    pub to: Option<u64>,
    pub rows: Option<(u32, Option<u32>)>,
    pub root: Option<TargetSpec>,
    pub png: Option<std::path::PathBuf>,
}
