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
    pointer: bool,
) -> Result<Reply, VerbError> {
    let deadline = Deadline::after(timeout.unwrap_or(DEFAULT_OPERATION_TIMEOUT_MS))
        .map_err(|error| VerbError::usage(error.message))?;
    let pointer_input = engine::pointer_allowed(pointer, std::env::var_os("DESKREF_POINTER"))?;
    let engine = engine::select(pointer_input)?;
    let mut session = session::open(session_id, &deadline)?;
    let mut context = VerbContext {
        engine: engine.as_ref(),
        session: session.as_mut(),
        deadline: &deadline,
        app,
    };
    execute_verb(verb, &mut context)
}

fn execute_verb(verb: Verb, context: &mut VerbContext<'_>) -> Result<Reply, VerbError> {
    let result = verb.execute(context);
    context.commit()?;
    result
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "view_golden_tests.rs"]
mod view_golden_tests;
