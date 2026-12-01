use super::{menu_path_errors as errors, menu_path_walk};
use agent_desktop_core::actions::menu_path_request::MenuPathRequest;
use agent_desktop_core::{Action, ActionResult, ActionStep, AdapterError, Deadline};

/// Resolves the whole path, then presses its last item once. Nothing is pressed when any segment is missing,
/// ambiguous or disabled.
pub(crate) fn press_menu_path(
    request: &MenuPathRequest,
    deadline: Deadline,
) -> Result<ActionResult, AdapterError> {
    let pid = i32::try_from(request.pid.get())
        .map_err(|_| AdapterError::internal("process id does not fit a macOS pid_t"))?;
    let resolved = menu_path_walk::resolve(pid, &request.segments, deadline)?;
    let outcome =
        crate::actions::ax_perform::perform_observed_action(&resolved.target, "AXPress", deadline);
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            menu_path_walk::close(resolved.opened.as_ref(), deadline);
            return Err(error);
        }
    };
    if !outcome.was_delivered() {
        menu_path_walk::close(resolved.opened.as_ref(), deadline);
        let last = request
            .segments
            .last()
            .map(String::as_str)
            .unwrap_or_default();
        return Err(errors::press_not_supported(last));
    }
    let step = ActionStep::succeeded("ax_press_menu_item").with_verified(outcome.was_verified());
    Ok(ActionResult::from_execution(&Action::Click, vec![step]))
}
