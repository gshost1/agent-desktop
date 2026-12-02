use serde_json::json;

use crate::{
    AppId, Observation, Reply, ViewReply,
    view::render::{options::Options, picture},
};

use super::context::VerbContext;

pub(crate) fn reply(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    observation: Observation,
    options: Options,
) -> Reply {
    let notes = ctx.session.notes();
    let (text, refs) = picture::render(&observation.model, ctx.session, &notes, options);
    let selection = (options.from.is_some() || options.to.is_some() || options.rows.is_some() || options.root.is_some()).then(|| {
        json!({"from": options.from, "to": options.to, "rows": options.rows, "root": options.root})
    });
    ctx.session.set_current_app(app);
    ctx.session.remember_model(&observation.model);
    ctx.session.set_cursor(app, observation.model.version);
    Reply::View(Box::new(ViewReply {
        observation,
        refs,
        notes,
        text,
        selection,
    }))
}
