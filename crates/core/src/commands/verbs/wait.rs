use serde_json::json;

use crate::{
    EngineLocator, Reply, Target, VerbError, WaitCondition, WaitReply,
    view::render::{header, literal},
};

use super::{
    context::VerbContext, qualifier::Qualifier, target, target_spec::TargetSpec,
    wait_spec::WaitSpec,
};

pub fn execute(ctx: &mut VerbContext<'_>, spec: WaitSpec) -> Result<Reply, VerbError> {
    if let WaitSpec::State { target, .. } = &spec {
        target::validate_ref(ctx, Some(target))?;
    }
    let arguments = arguments(&spec);
    let failure = failure(&spec, ctx);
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
        WaitSpec::State { target, state } => WaitCondition::State {
            target: target::resolve(ctx, &app, &target)?,
            state,
        },
    };
    let result = ctx.engine.wait(&app, &condition, ctx.deadline);
    let outcome = ctx.result(result, Some(&app))?;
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
        return Err(error);
    }
    Ok(Reply::Wait(Box::new(WaitReply {
        outcome,
        arguments,
        notes: header::render_notes(&ctx.session.notes()),
    })))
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
