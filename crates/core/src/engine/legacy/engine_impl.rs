use super::{
    degraded_inventory,
    legacy_engine::LegacyEngine,
    live_app::{LiveApp, started_ms},
    locate, locate_read, query, read_snapshots, read_window, read_window_refresh, window_inventory,
    window_read::WindowRead,
};
use crate::locator::live_locator::DeferredRowScan;
use crate::{
    ActionOutcome, AppId, AppModel, ChangesSince, Deadline, Delivery, Engine, EngineAction,
    EngineError, EngineLocator, NodeId, Observation, PlatformAdapter, ReadOut, RefusalCode,
    SearchOut, Target, WaitCondition, WaitOutcome, WindowSummary,
};

impl<A: PlatformAdapter + Send + Sync> Engine for LegacyEngine<A> {
    fn apps(&self, deadline: &Deadline) -> Result<Vec<AppId>, EngineError> {
        deadline.ensure_remaining()?;
        self.adapter
            .list_apps(*deadline)?
            .into_iter()
            .map(|info| {
                let started = started_ms(&self.adapter, &info, *deadline)?;
                Ok(LiveApp::new(info, started)?.id)
            })
            .collect()
    }

    fn windows(&self, app: &AppId, deadline: &Deadline) -> Result<Vec<WindowSummary>, EngineError> {
        self.with_state(app, *deadline, |live, state, file| {
            let infos = window_inventory::list(&self.adapter, &live.info, *deadline)?;
            let inventory = window_inventory::bind(
                &self.adapter,
                &mut state.table,
                &live.info,
                infos,
                *deadline,
            )?;
            live.verify(&self.adapter, *deadline)?;
            state.windows = inventory.bindings;
            state.save(file)?;
            Ok(inventory.summaries)
        })
    }

    fn model(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<AppModel, EngineError> {
        Ok(self.observe(app, window, None, deadline)?.model)
    }

    fn observe(
        &self,
        app: &AppId,
        window: Option<NodeId>,
        since: Option<u64>,
        deadline: &Deadline,
    ) -> Result<Observation, EngineError> {
        self.with_state(app, *deadline, |live, state, file| {
            let root_scoped =
                window.is_some_and(|id| state.window_id(id).is_none() && state.entry(id).is_some());
            let model = if let (true, Some(root)) = (root_scoped, window) {
                read_snapshots::read_root_subtree(&self.adapter, live, state, root, *deadline)?
            } else {
                read_window::read(
                    &self.adapter,
                    live,
                    state,
                    WindowRead::Observation(window),
                    *deadline,
                )?
                .model
            };
            let changes = since.map(|version| match state.history.changes_since(version) {
                ChangesSince::Changes(mut changes) if state.observation_busy => {
                    changes.records.clear();
                    changes.churn.clear();
                    changes.overflow = true;
                    ChangesSince::Changes(changes)
                }
                other => other,
            });
            state.save(file)?;
            Ok(Observation { model, changes })
        })
    }

    fn changes_since(
        &self,
        app: &AppId,
        version: u64,
        deadline: &Deadline,
    ) -> Result<ChangesSince, EngineError> {
        self.with_state(app, *deadline, |_, state, _| {
            let mut changes = state.history.changes_since(version);
            if state
                .history
                .latest()
                .is_some_and(super::degraded_inventory::cg_truncated)
                && let ChangesSince::Changes(changes) = &mut changes
            {
                changes.overflow = true;
            }
            Ok(changes)
        })
    }

    fn act(
        &self,
        app: &AppId,
        target: &Target,
        action: &EngineAction,
        deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        self.act_on(app, target, action, *deadline)
    }

    fn locate(
        &self,
        app: &AppId,
        locator: &EngineLocator,
        deadline: &Deadline,
    ) -> Result<Vec<NodeId>, EngineError> {
        self.with_state(app, *deadline, |live, state, file| {
            let read = locate_read::refresh(&self.adapter, live, state, locator, *deadline)?;
            let scan_ambiguous = read.locator_scan_ambiguous;
            let model = read.model;
            state.save(file)?;
            let candidates = locate::candidates(&model, &state.descriptions, locator);
            if scan_ambiguous && !degraded_inventory::cg_truncated(&model) {
                if let Err(error) = candidates {
                    if error.code == RefusalCode::LocateAmbiguous {
                        return Err(error);
                    }
                }
                return Err(locate::ambiguous(Vec::new()));
            }
            if degraded_inventory::cg_truncated(&model)
                && candidates.as_ref().is_err_and(|error| {
                    matches!(
                        error.code,
                        RefusalCode::LocateNotFound
                            | RefusalCode::LocateScopeNotFound
                            | RefusalCode::LocateNthOutOfRange
                    )
                })
            {
                return Err(degraded_inventory::incomplete_query());
            }
            candidates
        })
    }

    fn search(
        &self,
        app: &AppId,
        text: &str,
        role: Option<&str>,
        deadline: &Deadline,
    ) -> Result<SearchOut, EngineError> {
        self.with_state(app, *deadline, |live, state, file| {
            let locator = EngineLocator::Match {
                name: None,
                role: role.map(str::to_owned),
                text: Some(text.to_owned()),
                within: None,
                nth: None,
                after: None,
            };
            let scan = DeferredRowScan::for_locator(&locator);
            let read = read_window::read(
                &self.adapter,
                live,
                state,
                WindowRead::OnScreenScan { scan },
                *deadline,
            )?;
            let scan_complete = read.locator_scan_complete;
            let model = read.model;
            state.save(file)?;
            let exhaustive = model.truncated.is_none()
                || (scan_complete && !degraded_inventory::cg_truncated(&model));
            Ok(SearchOut {
                hits: query::search(&model, text, role),
                truncated: (!exhaustive).then(|| model.truncated.clone()).flatten(),
            })
        })
    }

    fn read(
        &self,
        app: &AppId,
        scope: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<ReadOut, EngineError> {
        self.with_state(app, *deadline, |live, state, file| {
            let window = scope.and_then(|id| state.window_for_node(id));
            let model =
                read_window_refresh::refresh(&self.adapter, live, state, window, *deadline)?;
            state.save(file)?;
            Ok(ReadOut {
                text: query::read(&model, scope)?,
                truncated: model.truncated.clone(),
            })
        })
    }

    fn screenshot(
        &self,
        app: &AppId,
        node: Option<NodeId>,
        deadline: &Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        self.capture(app, node, *deadline)
    }

    fn launch(&self, name: &str, deadline: &Deadline) -> Result<AppId, EngineError> {
        self.launch_app(name, *deadline)
    }

    fn quit(&self, app: &AppId, deadline: &Deadline) -> Result<Delivery, EngineError> {
        self.quit_app(app, *deadline)
    }

    fn focus(
        &self,
        app: &AppId,
        window: NodeId,
        deadline: &Deadline,
    ) -> Result<Delivery, EngineError> {
        self.focus_window(app, window, *deadline)
    }

    fn wait(
        &self,
        app: &AppId,
        condition: &WaitCondition,
        deadline: &Deadline,
    ) -> Result<WaitOutcome, EngineError> {
        self.wait_for(app, condition, *deadline)
    }
}

#[cfg(test)]
#[path = "engine_impl_cg_read_tests.rs"]
mod cg_read_tests;

#[cfg(test)]
#[path = "engine_impl_cg_review_tests.rs"]
mod cg_review_tests;

#[cfg(test)]
#[path = "outcome_model_tests.rs"]
mod outcome_model_tests;

#[cfg(test)]
#[path = "engine_impl_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "engine_impl_busy_tests.rs"]
mod busy_tests;

#[cfg(test)]
#[path = "engine_impl_out_tests.rs"]
mod out_tests;
