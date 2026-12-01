use crate::{AppId, Deadline, Engine, EngineError, RefusalCode, SessionState, VerbError};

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
        result.map_err(|error| VerbError::engine(error, self.session, app))
    }
}
