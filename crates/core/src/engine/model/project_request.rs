use super::window_source::WindowSource;
use crate::{AccessibilityNode, AppId, Truncation};

/// Everything one projection reads: the app, the version to stamp, its windows in order and its menubar.
pub(crate) struct ProjectRequest<'a> {
    pub app: AppId,
    pub version: u64,
    pub windows: Vec<WindowSource<'a>>,
    pub menubar: Option<&'a AccessibilityNode>,
    pub truncated: Option<Truncation>,
}
