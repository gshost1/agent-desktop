use super::fake_action_effects::FakeActionEffects;
use crate::actions::{menu_path_request::MenuPathRequest, select_text_request::SelectTextRequest};
use crate::{ActionResult, AdapterError, RefEntry};

#[derive(Default)]
pub(super) struct FakeActionSeams {
    pub(super) menus: Vec<MenuPathRequest>,
    pub(super) selections: Vec<(RefEntry, SelectTextRequest)>,
    pub(super) menu_result: Option<Result<ActionResult, AdapterError>>,
    pub(super) text_result: Option<Result<ActionResult, AdapterError>>,
    pub(super) strict_error: Option<AdapterError>,
    pub(super) menu_focus: Option<String>,
    pub(super) window_scrolls: usize,
    pub(super) effects: FakeActionEffects,
}
