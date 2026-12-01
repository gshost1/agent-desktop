mod engine;
mod session;

use agent_desktop_core::{
    DEFAULT_OPERATION_TIMEOUT_MS, Deadline, Reply, VerbError,
    commands::verbs::{context::VerbContext, verb::Verb},
};

pub(crate) fn execute(
    verb: Verb,
    app: Option<&str>,
    session_id: Option<&str>,
    timeout: Option<u64>,
) -> Result<Reply, VerbError> {
    let deadline = Deadline::after(timeout.unwrap_or(DEFAULT_OPERATION_TIMEOUT_MS))
        .map_err(|error| VerbError::usage(error.message))?;
    let engine = engine::select()?;
    let mut session = session::open(session_id);
    let mut context = VerbContext {
        engine: engine.as_ref(),
        session: session.as_mut(),
        deadline: &deadline,
        app,
    };
    let reply = verb.execute(&mut context)?;
    context.commit()?;
    Ok(reply)
}
