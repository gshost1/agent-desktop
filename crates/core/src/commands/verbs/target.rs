use crate::{
    Anchor, AppId, EngineLocator, RefNumber, Target, VerbError,
    view::render::{
        header,
        pipeline::{ActionContext, ChangeContext, PipelineInput, TailMode, render_tail},
    },
};

use super::{context::VerbContext, qualifier::Qualifier, target_spec::TargetSpec};

pub(crate) fn validate_ref(
    ctx: &mut VerbContext<'_>,
    spec: Option<&TargetSpec>,
) -> Result<(), VerbError> {
    if let Some(TargetSpec::Ref(text)) = spec {
        let number = ref_number(ctx, text)?;
        if ctx.session.owner(number).is_none() {
            return Err(stale(ctx, number));
        }
    }
    Ok(())
}

pub(crate) fn stale(ctx: &mut VerbContext<'_>, number: RefNumber) -> VerbError {
    let error = VerbError::new("stale_ref", format!("{number} is gone"));
    ctx.stale_ref(error, None, Some(number))
}

fn ref_number(ctx: &mut VerbContext<'_>, text: &str) -> Result<RefNumber, VerbError> {
    if let Some(number) = RefNumber::parse(text) {
        return Ok(number);
    }
    let digits = text.strip_prefix('e').unwrap_or_default();
    if !digits.is_empty() && !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit())
    {
        let error = VerbError::new("stale_ref", format!("this session did not give {text}"));
        return Err(ctx.stale_ref(error, None, None));
    }
    Err(VerbError::new(
        "ref_malformed",
        format!("{text:?} is not a ref; refs look like e12"),
    ))
}

pub(crate) fn resolve(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    spec: &TargetSpec,
) -> Result<Target, VerbError> {
    match spec {
        TargetSpec::Ref(text) => {
            let number = ref_number(ctx, text)?;
            let owner = ctx
                .session
                .owner(number)
                .ok_or_else(|| stale(ctx, number))?;
            if owner.app.pid != app.pid || owner.app.started_ms != app.started_ms {
                let mut error = VerbError::new(
                    "ref_other_app",
                    format!(
                        "{number} belongs to app {:?}, not {:?}",
                        owner.app.name, app.name
                    ),
                );
                error.hint = Some(format!("deskref open {:?}", owner.app.name));
                {
                    error.set_notes(header::render_notes(&ctx.session.notes()));
                    if let Some(current_app) = ctx.session.current_app() {
                        let cursor = ctx.session.cursor(&current_app);
                        if let Ok(observation) =
                            ctx.engine.observe(&current_app, None, cursor, ctx.deadline)
                        {
                            let tail = render_tail(
                                ctx.session,
                                PipelineInput {
                                    app: &current_app,
                                    mode: TailMode::Delta {
                                        empty_line: Some("no visible page change\n"),
                                        allow_first_look: true,
                                    },
                                    observation: Ok(observation),
                                    changes: ChangeContext {
                                        live_before: None,
                                        fallback_changes: None,
                                        authoritative_changes: None,
                                    },
                                    action: ActionContext {
                                        target: None,
                                        delivered: false,
                                    },
                                    options: Default::default(),
                                    notes: &[],
                                },
                            );
                            error.set_tail((!tail.effects.is_empty()).then_some(tail.effects));
                        }
                    }
                }
                return Err(error);
            }
            Ok(Target::Id { id: owner.id })
        }
        TargetSpec::Name {
            name,
            role,
            qualifier,
        } => {
            let (mut nth, mut within, mut after) = (None, None, None);
            match qualifier {
                Some(Qualifier::Nth(number)) => nth = Some(*number),
                Some(Qualifier::In(text)) => within = Some(Anchor::Text { text: text.clone() }),
                Some(Qualifier::After(text)) => after = Some(Anchor::Text { text: text.clone() }),
                None => {}
            }
            let role = role.and_then(role_name);
            Ok(Target::Locate {
                locator: EngineLocator::Match {
                    name: Some(name.clone()),
                    role,
                    text: None,
                    within,
                    nth,
                    after,
                },
            })
        }
        TargetSpec::Menu(segments) => Ok(Target::Locate {
            locator: EngineLocator::MenuPath {
                segments: segments.clone(),
            },
        }),
    }
}

pub(crate) fn role_name(role: crate::RoleWord) -> Option<String> {
    match serde_json::to_value(role) {
        Ok(serde_json::Value::String(name)) => Some(name),
        _ => None,
    }
}
