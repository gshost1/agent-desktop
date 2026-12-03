use crate::{
    AdapterError, InteractionLease, actions::action_request::ActionRequest,
    actions::action_result::ActionResult, adapter::native_handle::NativeHandle,
};

pub trait ActionOps: Send + Sync {
    fn headed_requirement_for_ref(
        &self,
        _entry: &crate::RefEntry,
        request: &ActionRequest,
        _deadline: crate::Deadline,
    ) -> Result<crate::HeadedRequirement, AdapterError> {
        Ok(request.headed_requirement())
    }

    fn headed_requirement(
        &self,
        _handle: &NativeHandle,
        request: &ActionRequest,
        _deadline: crate::Deadline,
    ) -> Result<crate::HeadedRequirement, AdapterError> {
        Ok(request.headed_requirement())
    }

    fn execute_action(
        &self,
        _handle: &NativeHandle,
        _request: ActionRequest,
        _lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        Err(AdapterError::not_supported("execute_action"))
    }

    /// Executes a scroll whose target core chose for the window's main area.
    /// The default keeps the element scroll behavior; an adapter that can
    /// rank the window's live scroll containers may use that evidence here.
    /// Explicit element and block scrolls always use `execute_action`.
    fn execute_window_scroll(
        &self,
        handle: &NativeHandle,
        request: ActionRequest,
        lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        self.execute_action(handle, request, lease)
    }

    fn scroll_into_view(
        &self,
        handle: &NativeHandle,
        lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        let _ = (handle, lease);
        Err(AdapterError::not_supported("scroll_into_view"))
    }

    /// Pages the scroll area at `handle`, or the nearest one that holds it,
    /// once toward `direction` without physical input, and reports whether
    /// its content moved.
    fn scroll_page(
        &self,
        handle: &NativeHandle,
        direction: &crate::Direction,
        lease: &InteractionLease,
    ) -> Result<crate::ScrollPage, AdapterError> {
        let _ = (handle, direction, lease);
        Err(AdapterError::not_supported("scroll_page"))
    }

    /// Prepare a ref for dispatch. An adapter may return a strictly verified
    /// handle when its own scroll supplies independent evidence of the same
    /// native object's movement. Otherwise the caller resolves the original
    /// ref again; scrolling alone never authorizes rebinding a target.
    fn scroll_ref_into_view(
        &self,
        _entry: &crate::RefEntry,
        handle: &NativeHandle,
        lease: &InteractionLease,
    ) -> Result<Option<NativeHandle>, AdapterError> {
        self.scroll_into_view(handle, lease)?;
        Ok(None)
    }

    /// Presses the menu item at the end of `request.segments`. Every segment is resolved against the live menu
    /// bar before anything is pressed, so a missing, ambiguous or disabled segment is refused with nothing sent.
    fn press_menu_path(
        &self,
        request: &crate::actions::menu_path_request::MenuPathRequest,
        deadline: crate::Deadline,
    ) -> Result<ActionResult, AdapterError> {
        let _ = (request, deadline);
        Err(AdapterError::not_supported("press_menu_path"))
    }

    /// Selects one occurrence of `request.text` inside the editable element at `handle`. Text that is missing, or
    /// repeated with no context to tell the repeats apart, is refused before the selection changes.
    fn select_text(
        &self,
        handle: &NativeHandle,
        request: &crate::actions::select_text_request::SelectTextRequest,
        deadline: crate::Deadline,
    ) -> Result<ActionResult, AdapterError> {
        let _ = (handle, request, deadline);
        Err(AdapterError::not_supported("select_text"))
    }
}
