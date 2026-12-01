use crate::adapter::{MacOSAdapter, ax_element};
use agent_desktop_core::{
    AccessibilityNode, AdapterError, AppInfo, Deadline, ElementState, LiveElement, NativeHandle,
    ObservationOps, ObservationRequest, ObservationRoot, ObservedTree, Rect, RefEntry, SurfaceInfo,
    TreeOptions, WindowFilter, WindowInfo, adapter::accessibility_window::AccessibilityWindow,
};

/// A macOS menu reads open by the time a ref opener returns, and 5 to 225 ms
/// after a raw click on its opener (median about 45 ms, 21 runs over three
/// apps), so the closed wait's hold is shorter than the default.
pub(crate) const MENU_OPENER_GRACE: std::time::Duration = std::time::Duration::from_millis(300);

impl ObservationOps for MacOSAdapter {
    fn menu_open(
        &self,
        process: agent_desktop_core::ProcessIdentity,
        deadline: Deadline,
    ) -> Result<bool, AdapterError> {
        crate::system::wait::menu_open(&process, deadline)
    }

    fn menu_opener_grace(&self) -> std::time::Duration {
        MENU_OPENER_GRACE
    }

    fn is_application_surface(&self, surface: agent_desktop_core::SnapshotSurface) -> bool {
        matches!(
            surface,
            agent_desktop_core::SnapshotSurface::Menu
                | agent_desktop_core::SnapshotSurface::Menubar
        )
    }

    fn is_nonspatial_target_with_deadline(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<bool, AdapterError> {
        crate::tree::native_menu::is_native_menu(ax_element(handle)?, deadline)
    }

    fn renderer_kind(
        &self,
        pid: agent_desktop_core::ProcessId,
        deadline: Deadline,
    ) -> Result<Option<agent_desktop_core::RendererKind>, AdapterError> {
        deadline.ensure_remaining()?;
        let Some(pid) = i32::try_from(pid.get()).ok().filter(|pid| *pid > 0) else {
            return Ok(None);
        };
        Ok(crate::system::renderer_kind::detect_chromium(pid))
    }

    fn process_started_ms(
        &self,
        pid: agent_desktop_core::ProcessId,
        _deadline: Deadline,
    ) -> Result<Option<u64>, AdapterError> {
        let pid = i32::try_from(pid.get())
            .map_err(|_| AdapterError::internal("process id does not fit a macOS pid_t"))?;
        Ok(
            crate::system::process::process_identity::ProcessIdentity::capture(pid)?
                .map(|identity| identity.started_ms()),
        )
    }

    fn focused_app(&self, deadline: Deadline) -> Result<Option<AppInfo>, AdapterError> {
        crate::system::focus::focused_app(deadline)
    }

    fn observe_tree(
        &self,
        root: ObservationRoot<'_>,
        request: &ObservationRequest,
    ) -> Result<ObservedTree, AdapterError> {
        crate::tree::query::observe_tree(root, request)
    }

    fn get_tree(
        &self,
        window: &WindowInfo,
        options: &TreeOptions,
        deadline: Deadline,
    ) -> Result<AccessibilityNode, AdapterError> {
        self.observe_tree(
            ObservationRoot::Window(window),
            &ObservationRequest::snapshot(options, deadline),
        )?
        .into_accessibility_tree()
    }

    fn resolve_element_strict(
        &self,
        entry: &RefEntry,
        deadline: Deadline,
    ) -> Result<NativeHandle, AdapterError> {
        crate::tree::resolve::resolve_element_with_deadline(entry, deadline)
    }

    fn retains_element_tokens(&self) -> bool {
        crate::tree::resolve::retained::tokens_available()
    }

    fn resolve_locator_anchor(
        &self,
        entry: &RefEntry,
        deadline: Deadline,
    ) -> Result<NativeHandle, AdapterError> {
        crate::tree::resolve::resolve_locator_anchor_with_deadline(entry, deadline)
    }

    fn prepare_window_inventory(&self) -> Result<(), AdapterError> {
        crate::system::connection_warmup::start_window_server();
        Ok(())
    }

    fn prepare_application_connection(
        &self,
        pid: agent_desktop_core::ProcessId,
    ) -> Result<(), AdapterError> {
        crate::system::connection_warmup::start_application(pid.get());
        Ok(())
    }

    fn list_windows(
        &self,
        filter: &WindowFilter,
        deadline: Deadline,
    ) -> Result<Vec<WindowInfo>, AdapterError> {
        crate::system::app::app_inventory::list_windows_until(
            filter,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn is_auxiliary_window(&self, window: &WindowInfo, deadline: Deadline) -> bool {
        crate::system::window::window_subrole::is_auxiliary_window(window, deadline)
    }

    fn list_accessibility_windows(
        &self,
        app: &AppInfo,
        deadline: Deadline,
    ) -> Result<Vec<AccessibilityWindow>, AdapterError> {
        crate::system::window::cg_window::ax::list(
            app,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn cached_windows(&self, app: &AppInfo) -> Result<Vec<WindowInfo>, AdapterError> {
        crate::system::window::cg_window::capture::cached_windows(app)
    }

    fn main_window(&self, windows: &[WindowInfo], deadline: Deadline) -> Option<String> {
        crate::system::window::window_main::main_window(windows, deadline)
    }

    fn list_apps(&self, deadline: Deadline) -> Result<Vec<AppInfo>, AdapterError> {
        crate::system::app::app_inventory::list_apps_complete_until(
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn list_apps_inventory(
        &self,
        deadline: Deadline,
    ) -> Result<agent_desktop_core::AppInventory, AdapterError> {
        crate::system::app::app_inventory::list_apps_inventory_until(
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn list_apps_scoped(
        &self,
        name: &str,
        bundle_id: Option<&str>,
        deadline: Deadline,
    ) -> Result<Vec<AppInfo>, AdapterError> {
        crate::system::app::app_inventory::list_apps_scoped_until(
            name,
            bundle_id,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn resolve_shell_surface(
        &self,
        surface: agent_desktop_core::SnapshotSurface,
        deadline: Deadline,
    ) -> Result<WindowInfo, AdapterError> {
        crate::tree::shell_surface::resolve_surface(
            surface,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn list_surfaces(
        &self,
        process: agent_desktop_core::ProcessIdentity,
        deadline: Deadline,
    ) -> Result<Vec<SurfaceInfo>, AdapterError> {
        let identity = crate::system::process::process_identity::require_core(&process)?;
        crate::tree::surface_inventory::list_surfaces_for_process(
            identity,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn list_engine_window_surfaces(
        &self,
        process: agent_desktop_core::ProcessIdentity,
        deadline: Deadline,
    ) -> Result<Vec<SurfaceInfo>, AdapterError> {
        let identity = crate::system::process::process_identity::require_core(&process)?;
        crate::tree::surface_inventory::list_engine_window_surfaces(
            identity,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn list_raised_surfaces(
        &self,
        process: agent_desktop_core::ProcessIdentity,
        deadline: Deadline,
    ) -> Result<Vec<SurfaceInfo>, AdapterError> {
        let identity = crate::system::process::process_identity::require_core(&process)?;
        crate::tree::surface_inventory::list_raised_surfaces_for_process(
            identity,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }

    fn hit_test(
        &self,
        handle: &NativeHandle,
        point: agent_desktop_core::Point,
        deadline: Deadline,
    ) -> Result<agent_desktop_core::adapter::hit_test::HitTestResult, AdapterError> {
        crate::tree::hit_test::hit_test_impl(handle, point, deadline)
    }

    fn get_live_value(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<Option<String>, AdapterError> {
        Ok(crate::actions::post_state::read_element_state(ax_element(handle)?, deadline)?.value)
    }

    fn get_live_state(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<Option<ElementState>, AdapterError> {
        Ok(Some(crate::actions::post_state::read_element_state(
            ax_element(handle)?,
            deadline,
        )?))
    }

    fn get_text_selection(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<Option<std::ops::Range<usize>>, AdapterError> {
        Ok(crate::tree::properties::attributes::selected_text_range(
            ax_element(handle)?,
            deadline,
        ))
    }

    fn get_live_actions(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<Option<Vec<String>>, AdapterError> {
        Ok(Some(crate::actions::post_state::read_live_actions(
            ax_element(handle)?,
            deadline,
        )?))
    }

    fn get_insertion_caret(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<Option<agent_desktop_core::Rect>, AdapterError> {
        Ok(crate::tree::properties::text_insertion::insertion_caret(
            ax_element(handle)?,
            deadline,
        ))
    }

    fn get_focused_insertion_caret(
        &self,
        process: Option<agent_desktop_core::ProcessId>,
        deadline: Deadline,
    ) -> Result<Option<agent_desktop_core::Rect>, AdapterError> {
        let pid = process
            .map(|process| i32::try_from(process.get()))
            .transpose()
            .map_err(|_| {
                AdapterError::new(
                    agent_desktop_core::ErrorCode::InvalidArgs,
                    "Process id is out of range",
                )
            })?;
        crate::tree::properties::text_insertion::focused_insertion_caret(pid, deadline)
    }

    fn get_live_element(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<LiveElement, AdapterError> {
        crate::actions::post_state::read_live_element(ax_element(handle)?, deadline)
    }

    fn get_element_bounds(
        &self,
        handle: &NativeHandle,
        deadline: Deadline,
    ) -> Result<Option<Rect>, AdapterError> {
        crate::tree::element_bounds::read_bounds_with_deadline(
            ax_element(handle)?,
            crate::tree::locator_deadline::from_operation(deadline)?,
        )
    }
}

#[cfg(test)]
#[path = "adapter_tests.rs"]
mod tests;
