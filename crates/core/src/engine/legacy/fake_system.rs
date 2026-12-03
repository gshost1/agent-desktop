use super::fake_adapter::FakeAdapter;
use crate::system::{
    launch_options::LaunchOptions, launch_presentation::LaunchPresentation,
    launch_result::LaunchResult,
};
use crate::{
    ActionResult, AdapterError, InputOps, InteractionLease, InteractionPolicy, KeyCombo,
    ProcessIdentity, SnapshotSurface, SystemOps, WindowInfo,
};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct FakeKeyEffects {
    pub(super) window_keys: Vec<(WindowInfo, KeyCombo)>,
    pub(super) app_keys: Vec<(ProcessIdentity, KeyCombo)>,
    pub(super) app_texts: Vec<(ProcessIdentity, String)>,
    pub(super) key_error: Option<AdapterError>,
}

#[derive(Default)]
pub(super) struct FakeLaunchEffects {
    pub(super) result: Option<Result<LaunchResult, AdapterError>>,
    pub(super) consumes_budget: bool,
    pub(super) attempts: FakeLaunchAttemptEffects,
}

#[derive(Default)]
pub(super) struct FakeLaunchAttemptEffects {
    pub(super) budgets: Vec<(u64, u64)>,
    pub(super) presentations: Vec<LaunchPresentation>,
    pub(super) focus: FakeFocusEffects,
}

#[derive(Default)]
pub(super) struct FakeFocusEffects {
    pub(super) processes: Vec<ProcessIdentity>,
    pub(super) results: VecDeque<Result<(), AdapterError>>,
}

#[derive(Default)]
pub(super) struct FakeSystemEffects {
    pub(super) keys: FakeKeyEffects,
    pub(super) launch: FakeLaunchEffects,
    pub(super) window_lists: VecDeque<Vec<WindowInfo>>,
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

impl InputOps for FakeAdapter {
    fn type_text_for_app(
        &self,
        process: ProcessIdentity,
        text: &str,
        _policy: InteractionPolicy,
        _lease: &InteractionLease,
    ) -> Result<ActionResult, AdapterError> {
        let system = &mut self.seams.lock().unwrap().effects.system;
        system.keys.app_texts.push((process, text.to_owned()));
        Ok(ActionResult::delivered_unverified("type_text").with_verified_delivery())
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
            .launch
            .attempts
            .budgets
            .push((options.timeout_ms, lease.deadline().remaining_ms()));
        system
            .launch
            .attempts
            .presentations
            .push(options.presentation);
        if system.launch.consumes_budget {
            crate::wait::deadline::sleep(lease.deadline().remaining());
        }
        system
            .launch
            .result
            .take()
            .unwrap_or_else(|| Err(AdapterError::not_supported("launch_app")))
    }

    fn focus_app(
        &self,
        process: ProcessIdentity,
        _lease: &InteractionLease,
    ) -> Result<(), AdapterError> {
        let system = &mut self.seams.lock().unwrap().effects.system;
        system.launch.attempts.focus.processes.push(process);
        system
            .launch
            .attempts
            .focus
            .results
            .pop_front()
            .unwrap_or(Ok(()))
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
        if let Some(error) = system.keys.key_error.take() {
            return Err(error);
        }
        system.keys.app_keys.push((process, combo.clone()));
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
        if let Some(error) = system.keys.key_error.take() {
            return Err(error);
        }
        system
            .keys
            .window_keys
            .push((window.clone(), combo.clone()));
        Ok(ActionResult::delivered_unverified("key").with_verified_delivery())
    }
}
