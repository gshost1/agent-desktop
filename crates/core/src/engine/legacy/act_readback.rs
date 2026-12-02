use crate::tree::state::{SECURE, SECURE_VALUE_MASK, has_state};
use crate::{AppModel, EngineAction, NodeId, Readback};

pub(super) fn readback(model: &AppModel, id: NodeId, action: &EngineAction) -> Option<Readback> {
    match action {
        EngineAction::Fill { .. } | EngineAction::Type { .. } | EngineAction::Select { .. } => {
            let control = super::model_walk::control(model, id)?;
            let value = control.value.as_deref()?;
            let value = if has_state(&control.state.states, SECURE) {
                if value.trim().is_empty() {
                    return None;
                }
                SECURE_VALUE_MASK
            } else {
                value
            };
            Some(Readback::Value {
                value: value.to_owned(),
            })
        }
        EngineAction::Focus => model.focused.map(|id| Readback::Focus { id }),
        _ => None,
    }
}
