use crate::{AppId, ChangesSince, Observation, Reply, ReplyRefs, ViewReply};

use super::{context::VerbContext, snap_options::SnapOptions};

pub(crate) fn reply(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    observation: Observation,
    selection: SnapOptions,
    root: Option<crate::NodeId>,
) -> Reply {
    let mut refs = ReplyRefs::default();
    for window in &observation.model.windows {
        refs.block(ctx.session, app, &window.body);
    }
    if let Some(menu) = &observation.model.menubar {
        refs.block(ctx.session, app, menu);
    }
    if let Some(ChangesSince::Changes(changes)) = &observation.changes {
        refs.changes(ctx.session, app, changes);
    }
    ctx.session.set_current_app(app);
    ctx.session.set_cursor(app, observation.model.version);
    Reply::View(Box::new(ViewReply {
        observation,
        refs,
        notes: ctx.session.notes(),
        from: selection.from,
        to: selection.to,
        rows: selection.rows,
        root,
    }))
}
