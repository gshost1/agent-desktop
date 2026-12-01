use serde::Serialize;
use serde_json::{Value, json};

use crate::{AppId, EngineError, WindowSummary};

#[derive(Debug, Serialize)]
pub struct AppWindows {
    pub app: AppId,
    pub windows: Option<Vec<WindowSummary>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

impl AppWindows {
    pub(crate) fn new(app: AppId, result: Result<Vec<WindowSummary>, EngineError>) -> Self {
        match result {
            Ok(windows) => Self {
                app,
                windows: Some(windows),
                error: None,
            },
            Err(error) => Self {
                app,
                windows: None,
                error: Some(json!({"code": error.code, "message": error.message})),
            },
        }
    }
}
