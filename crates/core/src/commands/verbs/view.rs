use serde_json::json;

use crate::{
    AppId, Observation, Reply, ViewReply,
    view::render::{
        options::Options,
        pipeline::{PipelineInput, TailMode, render_tail},
    },
};

use super::context::VerbContext;

pub(crate) fn reply(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    observation: Observation,
    options: Options,
) -> Reply {
    let notes = ctx.session.notes();
    let selection = (options.from.is_some() || options.to.is_some() || options.rows.is_some() || options.root.is_some()).then(|| {
        json!({"from": options.from, "to": options.to, "rows": options.rows, "root": options.root})
    });
    ctx.session.set_current_app(app);
    let observed = observation.clone();
    let tail = render_tail(
        ctx.session,
        PipelineInput {
            app,
            mode: TailMode::ForceFullView,
            observation: Ok(observation),
            live_before: None,
            fallback_changes: None,
            authoritative_changes: None,
            target: None,
            delivered: false,
            options,
            notes: &notes,
        },
    );
    Reply::View(Box::new(ViewReply {
        observation: observed,
        refs: tail.refs,
        notes,
        text: tail.effects,
        selection,
    }))
}
