use crate::{AccessibilityNode, WindowKind};

/// One window to project: its accessibility root and the window facts read beside it.
pub(crate) struct WindowSource<'a> {
    pub root: &'a AccessibilityNode,
    pub kind: WindowKind,
    pub title: String,
    pub on_screen: bool,
}
