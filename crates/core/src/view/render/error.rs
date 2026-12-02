use crate::{
    AppId, AppModel, ChangeSet, ChangesSince, Item, NodeId, Observation, RefNumber, SessionState,
};

use super::{
    delta::Delta,
    delta_model::{DeltaModel, block_word},
    literal,
    numbers::{Numbers, assign},
    options::Options,
    picture, token,
};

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

pub(crate) fn observation_effects(
    session: &mut dyn SessionState,
    app: &AppId,
    observation: &Observation,
    cursor: Option<u64>,
) -> String {
    let empty = ChangeSet {
        from: cursor.unwrap_or(observation.model.version),
        to: observation.model.version,
        records: Vec::new(),
        churn: Vec::new(),
        overflow: false,
    };
    let mut reason = None;
    let changes = match observation.changes.as_ref() {
        Some(ChangesSince::Gone) => {
            reason = Some("page changed: full view");
            &empty
        }
        Some(ChangesSince::Changes(changes)) if changes.overflow => {
            reason = Some("too many changes: full view");
            &empty
        }
        Some(ChangesSince::Changes(changes)) => changes,
        None if cursor.is_none() => {
            reason = Some("first look: full view");
            &empty
        }
        None => &empty,
    };
    if let Some(reason) = reason {
        let (view, _) = picture::render(&observation.model, session, &[], Options::default());
        return format!("{reason}\n{view}");
    }
    let before_model = session.model(app, changes.from);
    let mut delta = Delta {
        numbers: Numbers::new(session, app),
        before: DeltaModel(before_model.as_ref()),
        after: DeltaModel(Some(&observation.model)),
        target: None,
        identities: Vec::new(),
    };
    let out = delta.render(changes);
    let identities = delta.identities;
    let mut ordered: Vec<_> = delta.numbers.refs.into_iter().collect();
    ordered.sort_unstable_by_key(|(_, number)| *number);
    let ids: Vec<_> = ordered.iter().map(|(id, _)| *id).collect();
    let refs = assign(session, app, &ids);
    for (id, identity) in identities {
        if let Some(number) = refs.0.get(&id) {
            session.remember_ref_identity(*number, identity);
        }
    }
    out
}
