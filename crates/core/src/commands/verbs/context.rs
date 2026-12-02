use crate::{
    AppId, Deadline, Engine, EngineError, RefusalCode, SessionState, VerbError,
    view::render::{error::observation_effects, header},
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
        result.map_err(|error| {
            let picture = (error.code == RefusalCode::StaleRef
                || (error.code == RefusalCode::LocateNotFound && error.candidates.is_empty()))
            .then(|| {
                let app = app?;
                let cursor = self.session.cursor(app);
                let observation = self.engine.observe(app, None, cursor, self.deadline).ok()?;
                let effects = observation_effects(self.session, app, &observation, cursor);
                self.session.remember_model(&observation.model);
                self.session.set_cursor(app, observation.model.version);
                Some(effects)
            })
            .flatten();
            let model = (!error.candidates.is_empty())
                .then(|| app.and_then(|app| self.engine.model(app, None, self.deadline).ok()))
                .flatten();
            let mut error = VerbError::engine_with_model(error, self.session, app, model.as_ref());
            error.set_notes(header::render_notes(&self.session.notes()));
            error.set_tail(picture);
            error
        })
    }
}
