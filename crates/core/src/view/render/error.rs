use crate::{
    AppId, AppModel, Block, ChangeSet, ChangesSince, Control, Item, NodeId, Observation,
    SessionState,
};

use super::{
    delta::Delta,
    delta_model::DeltaModel,
    numbers::{Numbers, assign},
    options::Options,
    picture, token,
};

pub(crate) fn candidate_token(
    model: &AppModel,
    session: &mut dyn SessionState,
    app: &AppId,
    id: NodeId,
) -> Option<String> {
    let control = find_control(model, id)?;
    let number = session.number(&crate::RefOwner {
        app: app.clone(),
        id,
    });
    session.remember_ref_identity(number, token::identity(control, Some(number)));
    Some(token::delta(control, Some(number)))
}

fn find_control(model: &AppModel, id: NodeId) -> Option<&Control> {
    model
        .windows
        .iter()
        .map(|window| &window.body)
        .chain(model.menubar.iter())
        .find_map(|block| find_in(block, id))
}

fn find_in(block: &Block, id: NodeId) -> Option<&Control> {
    block.items.iter().find_map(|item| match item {
        Item::Control(control) if control.id == id => Some(control),
        Item::Block(block) => find_in(block, id),
        _ => None,
    })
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
    let mut delta = Delta {
        numbers: Numbers::new(session, app),
        before: DeltaModel(None),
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
