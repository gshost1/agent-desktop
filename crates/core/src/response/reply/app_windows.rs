use serde::Serialize;
use serde_json::{Value, json};

use crate::{AppId, EngineError, WindowSummary};

#[derive(Debug, Serialize)]
pub struct AppWindows {
    pub app: AppId,
    pub windows: Option<Vec<WindowSummary>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    /// `open` started the app, but its window was not ready before the deadline.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub window_pending: bool,
}

impl AppWindows {
    pub(crate) fn new(app: AppId, result: Result<Vec<WindowSummary>, EngineError>) -> Self {
        match result {
            Ok(windows) => Self {
                app,
                windows: Some(windows),
                error: None,
                window_pending: false,
            },
            Err(error) => Self::unread(app, error),
        }
    }

    /// An app `open` started whose window was not ready before the deadline.
    pub(crate) fn pending(app: AppId) -> Self {
        Self {
            app,
            windows: None,
            error: None,
            window_pending: true,
        }
    }

    fn unread(app: AppId, error: EngineError) -> Self {
        Self {
            app,
            windows: None,
            error: Some(json!({"code": error.code, "message": error.message})),
            window_pending: false,
        }
    }
}
