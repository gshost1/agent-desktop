use crate::ErrorCode;
use serde::{Deserialize, Serialize};

/// The closed refusal set: today's `ErrorCode` values, snake_case on the wire like tabref's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    PermDenied,
    ElementNotFound,
    AppNotFound,
    ActionFailed,
    ActionNotSupported,
    StaleRef,
    AmbiguousTarget,
    WindowNotFound,
    PlatformNotSupported,
    Timeout,
    InvalidArgs,
    NotificationNotFound,
    SnapshotNotFound,
    PolicyDenied,
    AppUnresponsive,
    Internal,
}

impl From<&ErrorCode> for RefusalCode {
    fn from(code: &ErrorCode) -> Self {
        match code {
            ErrorCode::PermDenied => Self::PermDenied,
            ErrorCode::ElementNotFound => Self::ElementNotFound,
            ErrorCode::AppNotFound => Self::AppNotFound,
            ErrorCode::ActionFailed => Self::ActionFailed,
            ErrorCode::ActionNotSupported => Self::ActionNotSupported,
            ErrorCode::StaleRef => Self::StaleRef,
            ErrorCode::AmbiguousTarget => Self::AmbiguousTarget,
            ErrorCode::WindowNotFound => Self::WindowNotFound,
            ErrorCode::PlatformNotSupported => Self::PlatformNotSupported,
            ErrorCode::Timeout => Self::Timeout,
            ErrorCode::InvalidArgs => Self::InvalidArgs,
            ErrorCode::NotificationNotFound => Self::NotificationNotFound,
            ErrorCode::SnapshotNotFound => Self::SnapshotNotFound,
            ErrorCode::PolicyDenied => Self::PolicyDenied,
            ErrorCode::AppUnresponsive => Self::AppUnresponsive,
            ErrorCode::Internal => Self::Internal,
        }
    }
}
