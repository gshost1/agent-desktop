use super::fake_adapter::FakeAdapter;
use crate::system::{
    launch_options::LaunchOptions, launch_presentation::LaunchPresentation,
    launch_result::LaunchResult,
};
use crate::{
    ActionResult, AdapterError, InteractionLease, InteractionPolicy, KeyCombo, ProcessIdentity,
    SnapshotSurface, SystemOps, WindowInfo,
};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct FakeSystemEffects {
    pub(super) window_keys: Vec<(WindowInfo, KeyCombo)>,
    pub(super) app_keys: Vec<(ProcessIdentity, KeyCombo)>,
    pub(super) key_error: Option<AdapterError>,
    pub(super) launch_result: Option<Result<LaunchResult, AdapterError>>,
    pub(super) launch_consumes_budget: bool,
    pub(super) launch_budgets: Vec<(u64, u64)>,
    pub(super) launch_presentations: Vec<LaunchPresentation>,
    pub(super) window_lists: VecDeque<Vec<WindowInfo>>,
    pub(super) focus_processes: Vec<ProcessIdentity>,
    pub(super) focus_results: VecDeque<Result<(), AdapterError>>,
}

impl FakeAdapter {
    pub(super) fn inventory(&self) -> Vec<WindowInfo> {
        self.seams
            .lock()
            .unwrap()
            .effects
            .system
            .window_lists
            .pop_front()
            .unwrap_or_else(|| self.windows.lock().unwrap().clone())
    }
}

impl SystemOps for FakeAdapter {
    crate::adapter::guarded_interaction_lease!();
    crate::adapter::exact_window_focus!();

    fn launch_app(
        &self,
        _name: &str,
        options: &LaunchOptions,
        lease: &InteractionLease,
    ) -> Result<LaunchResult, AdapterError> {
        let system = &mut self.seams.lock().unwrap().effects.system;
        system
            .launch_budgets
            .push((options.timeout_ms, lease.deadline().remaining_ms()));
        system.launch_presentations.push(options.presentation);
        if system.launch_consumes_budget {
            crate::wait::deadline::sleep(lease.deadline().remaining());
        }
        system
            .launch_result
            .take()
            .unwrap_or_else(|| Err(AdapterError::not_supported("launch_app")))
    }

    fn focus_app(
        &self,
        process: ProcessIdentity,
        _lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        let system = &mut self.seams.lock().unwrap().effects.system;
        system.focus_processes.push(process);
        system.focus_results.pop_front().unwrap_or(Ok(()))
    }

    fn activate_renderer_accessibility(
        &self,
        process: ProcessIdentity,
        _lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        let renderer = &mut self.seams.lock().unwrap().effects.renderer;
        renderer.activations.push(process);
        renderer.activation_error.take().map_or(Ok(()), Err)
    }

    fn supported_surfaces(&self) -> Vec<SnapshotSurface> {
        let mut surfaces = vec![SnapshotSurface::Window];
        if self.trees.lock().unwrap().contains_key("menubar") {
            surfaces.push(SnapshotSurface::Menubar);
        }
        surfaces
    }

    fn press_key_for_app(
        &self,
        process: ProcessIdentity,
        combo: &KeyCombo,
        _policy: InteractionPolicy,
        _lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        let system = &mut self.seams.lock().unwrap().effects.system;
        if let Some(error) = system.key_error.take() {
            return Err(error);
        }
        system.app_keys.push((process, combo.clone()));
        Ok(ActionResult::delivered_unverified("key").with_verified_delivery())
    }

    fn press_key_for_window(
        &self,
        window: &WindowInfo,
        combo: &KeyCombo,
        _policy: InteractionPolicy,
        _lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        let system = &mut self.seams.lock().unwrap().effects.system;
        if let Some(error) = system.key_error.take() {
            return Err(error);
        }
        system.window_keys.push((window.clone(), combo.clone()));
        Ok(ActionResult::delivered_unverified("key").with_verified_delivery())
    }
}
