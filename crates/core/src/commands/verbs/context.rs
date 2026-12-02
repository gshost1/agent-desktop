use crate::{
    AppId, Deadline, Engine, EngineError, RefNumber, RefOwner, RefusalCode, SessionState, Target,
    VerbError,
    view::render::{
        header,
        pipeline::{ActionContext, ChangeContext, PipelineInput, TailMode, render_tail},
    },
};

pub struct VerbContext<'a> {
    pub engine: &'a dyn Engine,
    pub session: &'a mut dyn SessionState,
    pub deadline: &'a Deadline,
    pub app: Option<&'a str>,
}

impl VerbContext<'_> {
    pub(crate) fn current_app(&mut self) -> Result<AppId, VerbError> {
        if let Some(name) = self.app {
            let result = self.engine.apps(self.deadline);
            let apps = self.result(result, None)?;
            return apps
                .iter()
                .find(|app| app.name == name)
                .or_else(|| {
                    apps.iter()
                        .find(|app| app.name.to_lowercase() == name.to_lowercase())
                })
                .cloned()
                .ok_or_else(|| {
                    let names: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
                    VerbError::refusal(
                        RefusalCode::AppNotFound,
                        format!("no app named {name:?}; running: {}", names.join(", ")),
                    )
                });
        }
        if let Some(app) = self.session.current_app() {
            return Ok(app);
        }
        let result = self.engine.apps(self.deadline);
        self.result(result, None)?
            .into_iter()
            .next()
            .ok_or_else(|| VerbError::refusal(RefusalCode::AppNotFound, "no running apps"))
    }

    pub fn commit(&mut self) -> Result<(), VerbError> {
        self.session.commit().map_err(VerbError::from)
    }

    pub(crate) fn result<T>(
        &mut self,
        result: Result<T, EngineError>,
        app: Option<&AppId>,
    ) -> Result<T, VerbError> {
        self.result_for_target(result, app, None)
    }

    pub(crate) fn result_for_target<T>(
        &mut self,
        result: Result<T, EngineError>,
        app: Option<&AppId>,
        target: Option<&Target>,
    ) -> Result<T, VerbError> {
        self.result_for_target_and_model(result, app, target, None)
    }

    pub(crate) fn result_for_target_and_model<T>(
        &mut self,
        result: Result<T, EngineError>,
        app: Option<&AppId>,
        target: Option<&Target>,
        live_model: Option<&crate::AppModel>,
    ) -> Result<T, VerbError> {
        result.map_err(|error| {
            let stale = error.code == RefusalCode::StaleRef;
            let number = target
                .and_then(|target| match target {
                    Target::Id { id } => Some(*id),
                    _ => None,
                })
                .and_then(|id| {
                    app.and_then(|app| {
                        self.session.existing(&RefOwner {
                            app: app.clone(),
                            id,
                        })
                    })
                });
            let tail = (!stale
                && error.code == RefusalCode::LocateNotFound
                && error.candidates.is_empty())
            .then(|| {
                let app = app?;
                let cursor = self.session.cursor(app);
                let observation = self.engine.observe(app, None, cursor, self.deadline).ok()?;
                let tail = render_tail(
                    self.session,
                    PipelineInput {
                        app,
                        mode: TailMode::Delta {
                            empty_line: Some("no visible page change\n"),
                            allow_first_look: true,
                        },
                        observation: Ok(observation),
                        changes: ChangeContext {
                            live_before: None,
                            fallback_changes: None,
                            authoritative_changes: None,
                        },
                        action: ActionContext {
                            target: None,
                            delivered: false,
                        },
                        options: Default::default(),
                        notes: &[],
                    },
                );
                (!tail.effects.is_empty()).then_some(tail.effects)
            })
            .flatten();
            let needs_model = !error.candidates.is_empty()
                || matches!(
                    error.code,
                    RefusalCode::ElementDisabled
                        | RefusalCode::ElementHidden
                        | RefusalCode::ElementReadonly
                        | RefusalCode::ElementZeroSize
                        | RefusalCode::ElementNotPressable
                        | RefusalCode::NotEditable
                        | RefusalCode::ActionFailed
                        | RefusalCode::ActionNotSupported
                        | RefusalCode::OptionUnavailable
                        | RefusalCode::OptionAmbiguous
                );
            let model = needs_model
                .then(|| {
                    app.and_then(|app| {
                        let live = live_model.cloned();
                        let cached = self.session.latest_model(app);
                        let target_node =
                            crate::response::reply::verb_error::refusal_node(&error, target);
                        let complete = |model: &crate::AppModel| {
                            error
                                .candidates
                                .iter()
                                .all(|id| super::model_target::control_at(model, *id).is_some())
                                && target_node.is_none_or(|id| {
                                    super::model_target::control_at(model, id).is_some()
                                })
                        };
                        live.filter(complete)
                            .or_else(|| cached.filter(complete))
                            .or_else(|| self.engine.model(app, None, self.deadline).ok())
                    })
                })
                .flatten();
            let mut error =
                VerbError::engine_for_target(error, self.session, app, model.as_ref(), target);
            error.set_notes(header::render_notes(&self.session.notes()));
            if stale {
                return self.stale_ref(error, app, number);
            }
            error.set_tail(tail);
            error
        })
    }

    pub(crate) fn stale_ref(
        &mut self,
        mut error: VerbError,
        app: Option<&AppId>,
        number: Option<RefNumber>,
    ) -> VerbError {
        if let Some(number) = number
            && let Some(identity) = self.session.ref_identity(number)
        {
            let suffix = format!(" (was {identity})");
            if !error.message.contains(&suffix) {
                error.message.push_str(&suffix);
            }
        }
        error.set_notes(header::render_notes(&self.session.notes()));
        let app = app.cloned().or_else(|| self.session.current_app());
        let Some(app) = app else {
            return error;
        };
        let cursor = self.session.cursor(&app);
        let Ok(observation) = self.engine.observe(&app, None, cursor, self.deadline) else {
            return error;
        };
        let tail = render_tail(
            self.session,
            PipelineInput {
                app: &app,
                mode: TailMode::ForceFullView,
                observation: Ok(observation),
                changes: ChangeContext {
                    live_before: None,
                    fallback_changes: None,
                    authoritative_changes: None,
                },
                action: ActionContext {
                    target: None,
                    delivered: false,
                },
                options: Default::default(),
                notes: &[],
            },
        );
        error.set_tail((!tail.effects.is_empty()).then_some(tail.effects));
        error
    }
}
