use serde_json::json;

use crate::{
    EngineLocator, Reply, ReplyRefs, Target, VerbError, WaitCondition, WaitReply,
    view::render::{delta_render, header, literal, options::Options, picture, token},
};

use super::{
    context::VerbContext, model_target, qualifier::Qualifier, target, target_spec::TargetSpec,
    wait_spec::WaitSpec,
};

pub fn execute(ctx: &mut VerbContext<'_>, spec: WaitSpec) -> Result<Reply, VerbError> {
    if let WaitSpec::State { target, .. } = &spec {
        target::validate_ref(ctx, Some(target))?;
    }
    let arguments = arguments(&spec);
    let failure_spec = spec.clone();
    let app = ctx.current_app()?;
    let condition = match spec {
        WaitSpec::Text(text) => WaitCondition::Text { text },
        WaitSpec::Gone(text) => WaitCondition::Gone {
            target: Target::Locate {
                locator: EngineLocator::Match {
                    name: None,
                    role: None,
                    text: Some(text),
                    within: None,
                    nth: None,
                    after: None,
                },
            },
        },
        WaitSpec::Window(title) => WaitCondition::Window {
            title: Some(title),
            kind: None,
        },
        WaitSpec::State { target, state } => {
            let resolved = target::resolve(ctx, &app, &target)?;
            remember_identity(ctx, &app, &target, &resolved)?;
            WaitCondition::State {
                target: resolved,
                state,
            }
        }
    };
    let failure = failure(&failure_spec, ctx);
    let result = ctx.engine.wait(&app, &condition, ctx.deadline);
    let target = match &condition {
        WaitCondition::State { target, .. } => Some(target),
        _ => None,
    };
    let outcome = ctx.result_for_target(result, Some(&app), target)?;
    let (effects, refs) = effects(ctx, &app, &outcome)?;
    ctx.session.set_cursor(&app, outcome.version);
    if !outcome.met {
        let (what, preposition) = failure;
        let mut error = VerbError::new(
            "wait_timeout",
            format!(
                "{what} {preposition} {}",
                seconds(ctx.deadline.timeout_ms())
            ),
        );
        error.details = Some(json!(outcome));
        error.set_notes(header::render_notes(&ctx.session.notes()));
        error.set_tail(effects);
        return Err(error);
    }
    Ok(Reply::Wait(Box::new(WaitReply {
        outcome,
        arguments,
        notes: header::render_notes(&ctx.session.notes()),
        effects: effects.unwrap_or_default(),
        refs,
    })))
}

fn effects(
    ctx: &mut VerbContext<'_>,
    app: &crate::AppId,
    outcome: &crate::WaitOutcome,
) -> Result<(Option<String>, ReplyRefs), VerbError> {
    let empty = outcome.changes.records.is_empty()
        && outcome.changes.churn.is_empty()
        && !outcome.changes.overflow;
    if empty {
        let text = (!outcome.met).then(|| "no visible page change\n".into());
        return Ok((text, ReplyRefs::default()));
    }
    let before = ctx.session.model(app, outcome.changes.from);
    let result = ctx.engine.model(app, None, ctx.deadline);
    let model = ctx.result(result, Some(app))?;
    ctx.session.remember_model(&model);
    if before.is_none() && !outcome.changes.records.is_empty() && !outcome.changes.overflow {
        let (outside, mut refs) =
            delta_render::outside_cap(ctx.session, app, None, Some(&model), &outcome.changes);
        let (view, view_refs) = picture::render(&model, ctx.session, &[], Options::default());
        refs.0.extend(view_refs.0);
        return Ok((
            Some(format!(
                "{outside}page changed: full view
{view}"
            )),
            refs,
        ));
    }
    let (text, refs) = delta_render::effects(
        ctx.session,
        app,
        before.as_ref(),
        Some(&model),
        &outcome.changes,
    );
    Ok((Some(text), refs))
}

fn remember_identity(
    ctx: &mut VerbContext<'_>,
    app: &crate::AppId,
    spec: &TargetSpec,
    resolved: &Target,
) -> Result<(), VerbError> {
    let TargetSpec::Ref(text) = spec else {
        return Ok(());
    };
    let Some(number) = crate::RefNumber::parse(text) else {
        return Ok(());
    };
    if ctx.session.ref_identity(number).is_some() {
        return Ok(());
    }
    let Target::Id { id } = resolved else {
        return Ok(());
    };
    let result = ctx.engine.model(app, None, ctx.deadline);
    let model = ctx.result(result, Some(app))?;
    if let Some(control) = model_target::control_at(&model, *id) {
        ctx.session
            .remember_ref_identity(number, token::identity(control, Some(number)));
    }
    Ok(())
}

fn arguments(spec: &WaitSpec) -> String {
    match spec {
        WaitSpec::Text(text) => format!("--text {}", quoted(text)),
        WaitSpec::Gone(text) => format!("--gone {}", quoted(text)),
        WaitSpec::Window(title) => format!("--window {}", quoted(title)),
        WaitSpec::State { target, state } => {
            format!("--ref {} --state {}", target_text(target), quoted(state))
        }
    }
}

fn failure(spec: &WaitSpec, ctx: &VerbContext<'_>) -> (String, &'static str) {
    match spec {
        WaitSpec::Text(text) => (format!("{} did not appear", quoted(text)), "in"),
        WaitSpec::Gone(text) => (format!("{} was still shown", quoted(text)), "after"),
        WaitSpec::Window(title) => (format!("no window {} appeared", quoted(title)), "in"),
        WaitSpec::State { target, state } => {
            let target = state_target(ctx, target);
            (format!("{target} was not {state}"), "after")
        }
    }
}

fn state_target(ctx: &VerbContext<'_>, target: &TargetSpec) -> String {
    if let TargetSpec::Ref(text) = target
        && let Some(number) = crate::RefNumber::parse(text)
        && let Some(identity) = ctx.session.ref_identity(number)
    {
        return identity;
    }
    target_text(target)
}

fn target_text(target: &TargetSpec) -> String {
    match target {
        TargetSpec::Ref(text) => text.clone(),
        TargetSpec::Name {
            name,
            role,
            qualifier,
        } => {
            let mut out = role.map_or_else(String::new, |role| {
                format!("{} ", target::role_name(role).unwrap_or_default())
            });
            out.push_str(&quoted(name));
            match qualifier {
                Some(Qualifier::Nth(n)) => out.push_str(&format!(" nth {n}")),
                Some(Qualifier::In(text)) => out.push_str(&format!(" in {}", quoted(text))),
                Some(Qualifier::After(text)) => out.push_str(&format!(" after {}", quoted(text))),
                None => {}
            }
            out
        }
        TargetSpec::Menu(segments) => format!("menu {}", quoted(&segments.join(" > "))),
    }
}

fn quoted(text: &str) -> String {
    literal::quote(&literal::one_line(text))
}

fn seconds(ms: u64) -> String {
    if ms % 1_000 == 0 {
        format!("{}s", ms / 1_000)
    } else {
        format!("{:.1}s", ms as f64 / 1_000.0)
    }
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;
