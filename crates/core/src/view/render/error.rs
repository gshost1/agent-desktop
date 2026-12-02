use crate::{AppId, AppModel, Item, NodeId, RefNumber, SessionState};

use super::{
    delta_model::{DeltaModel, block_word},
    literal, token,
};

pub(crate) fn candidate_exists(model: &AppModel, id: NodeId) -> bool {
    DeltaModel(Some(model)).find(id).is_some()
}

pub(crate) fn candidate_token(
    model: &AppModel,
    session: &mut dyn SessionState,
    app: &AppId,
    id: NodeId,
) -> Option<(String, Option<RefNumber>)> {
    let (item, _) = DeltaModel(Some(model)).find(id)?;
    Some(match item {
        Item::Control(control) => {
            let number = session.number(&crate::RefOwner {
                app: app.clone(),
                id,
            });
            session.remember_ref_identity(number, token::identity(control, Some(number)));
            (token::delta(control, Some(number)), Some(number))
        }
        Item::Block(block) => (block_candidate(block), None),
        Item::Text(text) => (
            literal::quote(&literal::one_line(&literal::cap(&text.text, 80))),
            None,
        ),
    })
}

fn block_candidate(block: &crate::Block) -> String {
    let kind = block_word(&block.kind);
    let label = literal::label(block.label.as_deref().unwrap_or_default());
    if label.is_empty() {
        format!("[{kind}]")
    } else {
        format!("[{kind} {label}]")
    }
}
