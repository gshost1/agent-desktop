use serde_json::Value;

use crate::{AppId, Control, RefNumber, Target};

pub(crate) struct RefusalParts<'a> {
    pub raw: &'a str,
    pub app: Option<&'a AppId>,
    pub target: Option<&'a Target>,
    pub details: Option<&'a Value>,
    pub control: Option<(&'a Control, Option<RefNumber>)>,
    pub candidates: usize,
    pub stale_number: Option<RefNumber>,
}
