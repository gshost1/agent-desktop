use serde::Serialize;

use crate::{AppId, WindowSummary};

#[derive(Debug, Serialize)]
pub struct AppWindows {
    pub app: AppId,
    pub windows: Vec<WindowSummary>,
}
