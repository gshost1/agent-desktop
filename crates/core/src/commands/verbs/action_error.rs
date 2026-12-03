use crate::{EngineAction, EngineError, NodeId, Target, actions::engine_action_operation};

pub(crate) fn refusal_context(
    error: EngineError,
    target: &Target,
    action: &EngineAction,
) -> EngineError {
    let id = error
        .details
        .as_ref()
        .and_then(|details| details.get("node_id"))
        .and_then(serde_json::Value::as_u64)
        .map(NodeId)
        .or(match target {
            Target::Id { id } => Some(*id),
            _ => None,
        })
        .or(match error.candidates.as_slice() {
            [id] => Some(*id),
            _ => None,
        });
    engine_action_operation::with_action_context(error, id, action)
}
