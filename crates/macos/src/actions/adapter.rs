use agent_desktop_core::{
    Action, ActionOps, ActionResult, ActionStep, AdapterError, InteractionLease, NativeHandle,
    ObservationOps, StepMechanism, actions::action_request::ActionRequest,
};

use crate::adapter::{MacOSAdapter, ax_element};

impl ActionOps for MacOSAdapter {
    fn headed_requirement_for_ref(
        &self,
        entry: &agent_desktop_core::RefEntry,
        request: &ActionRequest,
        deadline: agent_desktop_core::Deadline,
    ) -> Result<agent_desktop_core::HeadedRequirement, AdapterError> {
        crate::actions::native_menu::headed_requirement(request, || {
            let handle = self.resolve_element_strict(entry, deadline)?;
            crate::tree::native_menu::is_native_menu(ax_element(&handle)?, deadline)
        })
    }

    fn headed_requirement(
        &self,
        handle: &NativeHandle,
        request: &ActionRequest,
        deadline: agent_desktop_core::Deadline,
    ) -> Result<agent_desktop_core::HeadedRequirement, AdapterError> {
        crate::actions::native_menu::headed_requirement(request, || {
            crate::tree::native_menu::is_native_menu(ax_element(handle)?, deadline)
        })
    }

    fn execute_action(
        &self,
        handle: &NativeHandle,
        request: ActionRequest,
        lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        if handle.is_null() {
            return execute_global_action(request, lease);
        }
        crate::actions::perform_action(ax_element(handle)?, &request, lease.deadline(), false)
    }

    fn execute_window_scroll(
        &self,
        handle: &NativeHandle,
        request: ActionRequest,
        lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        if handle.is_null() {
            return execute_global_action(request, lease);
        }
        crate::actions::perform_action(ax_element(handle)?, &request, lease.deadline(), true)
    }

    fn scroll_into_view(
        &self,
        handle: &NativeHandle,
        lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        crate::actions::scroll::scroll_into_view::scroll_into_view_impl(
            ax_element(handle)?,
            lease.deadline(),
        )
    }

    fn scroll_page(
        &self,
        handle: &NativeHandle,
        direction: &agent_desktop_core::Direction,
        lease: &InteractionLease,
    ) -> Result<agent_desktop_core::ScrollPage, AdapterError> {
        crate::actions::scroll::scroll_search::page_scroll_area(
            ax_element(handle)?,
            direction,
            lease.deadline(),
        )
    }

    fn press_menu_path(
        &self,
        request: &agent_desktop_core::actions::menu_path_request::MenuPathRequest,
        deadline: agent_desktop_core::Deadline,
    ) -> Result<ActionResult, AdapterError> {
        crate::actions::menu_path::menu_path_press::press_menu_path(request, deadline)
    }

    fn select_text(
        &self,
        handle: &NativeHandle,
        request: &agent_desktop_core::actions::select_text_request::SelectTextRequest,
        deadline: agent_desktop_core::Deadline,
    ) -> Result<ActionResult, AdapterError> {
        crate::actions::select_text::select_text(ax_element(handle)?, request, deadline)
    }
}

fn execute_global_action(
    request: ActionRequest,
    lease: &InteractionLease,
) -> Result<ActionResult, AdapterError> {
    let Action::PressKey(combo) = request.action else {
        return Err(AdapterError::not_supported("global element action"));
    };
    crate::input::keyboard::synthesize_key(&combo, None, lease.deadline())?;
    Ok(
        ActionResult::delivered_unverified("press_key").with_steps(vec![
            ActionStep::succeeded("CGEventPost")
                .with_mechanism(StepMechanism::PhysicalSynthetic)
                .with_verified(false),
        ]),
    )
}
