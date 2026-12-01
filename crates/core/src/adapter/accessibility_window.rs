use crate::WindowInfo;

#[derive(Debug)]
pub struct AccessibilityWindow {
    pub info: WindowInfo,
    pub surface_kind: Option<String>,
}
