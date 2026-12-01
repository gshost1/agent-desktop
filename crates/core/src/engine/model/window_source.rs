use crate::{AccessibilityNode, WindowKind};

/// One window to project: its accessibility root, stable window key, and window facts read beside it.
pub(crate) struct WindowSource<'a> {
    pub root: &'a AccessibilityNode,
    pub key: String,
    pub kind: WindowKind,
    pub title: String,
    pub on_screen: bool,
}
