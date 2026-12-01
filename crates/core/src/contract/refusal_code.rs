use crate::ErrorCode;
use serde::{Deserialize, Serialize};

/// The closed refusal set, snake_case on the wire. Locate and element codes are the shared core table from
/// tabref's format spec; the rest exist only on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    LocateNotFound,
    LocateAmbiguous,
    LocateNthOutOfRange,
    LocateScopeNotFound,
    ElementDisabled,
    ElementHidden,
    ElementReadonly,
    ElementZeroSize,
    ElementNotPressable,
    NotEditable,
    OptionUnavailable,
    OptionAmbiguous,
    DeadlineBeforeSend,
    RefMalformed,
    StaleRef,
    AppNotFound,
    WindowNotFound,
    MenuPathNotFound,
    PermDenied,
    AppUnresponsive,
    ActionFailed,
    ActionNotSupported,
    Timeout,
    InvalidArgs,
    PolicyDenied,
    PlatformNotSupported,
    Internal,
}

impl From<&ErrorCode> for RefusalCode {
    fn from(code: &ErrorCode) -> Self {
        match code {
            ErrorCode::PermDenied => Self::PermDenied,
            ErrorCode::ElementNotFound => Self::LocateNotFound,
            ErrorCode::AppNotFound => Self::AppNotFound,
            ErrorCode::ActionFailed => Self::ActionFailed,
            ErrorCode::ActionNotSupported => Self::ActionNotSupported,
            ErrorCode::StaleRef => Self::StaleRef,
            ErrorCode::AmbiguousTarget => Self::LocateAmbiguous,
            ErrorCode::WindowNotFound => Self::WindowNotFound,
            ErrorCode::PlatformNotSupported => Self::PlatformNotSupported,
            ErrorCode::Timeout => Self::Timeout,
            ErrorCode::InvalidArgs => Self::InvalidArgs,
            ErrorCode::NotificationNotFound => Self::LocateNotFound,
            ErrorCode::SnapshotNotFound => Self::StaleRef,
            ErrorCode::PolicyDenied => Self::PolicyDenied,
            ErrorCode::AppUnresponsive => Self::AppUnresponsive,
            ErrorCode::Internal => Self::Internal,
        }
    }
}
