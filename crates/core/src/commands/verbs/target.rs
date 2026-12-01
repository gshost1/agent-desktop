use crate::{AppId, EngineLocator, NodeId, RefNumber, Target, VerbError};

use super::{context::VerbContext, qualifier::Qualifier, target_spec::TargetSpec};

pub(crate) fn validate_ref(
    ctx: &VerbContext<'_>,
    spec: Option<&TargetSpec>,
) -> Result<(), VerbError> {
    if let Some(TargetSpec::Ref(text)) = spec {
        let number = ref_number(text)?;
        if ctx.session.owner(number).is_none() {
            return Err(stale(number));
        }
    }
    Ok(())
}

fn stale(number: RefNumber) -> VerbError {
    VerbError::new("stale_ref", format!("this session did not give {number}"))
}

fn ref_number(text: &str) -> Result<RefNumber, VerbError> {
    if let Some(number) = RefNumber::parse(text) {
        return Ok(number);
    }
    let digits = text.strip_prefix('e').unwrap_or_default();
    if !digits.is_empty() && !digits.starts_with('0') && digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(VerbError::new(
            "stale_ref",
            format!("this session did not give {text}"),
        ));
    }
    Err(VerbError::new(
        "ref_malformed",
        format!("invalid ref {text:?}"),
    ))
}

pub(crate) fn resolve(
    ctx: &mut VerbContext<'_>,
    app: &AppId,
    spec: &TargetSpec,
) -> Result<Target, VerbError> {
    match spec {
        TargetSpec::Ref(text) => {
            let number = ref_number(text)?;
            let owner = ctx.session.owner(number).ok_or_else(|| stale(number))?;
            if owner.app.pid != app.pid {
                let mut error = VerbError::new(
                    "ref_other_app",
                    format!(
                        "{number} belongs to app {:?}, not {:?}",
                        owner.app.name, app.name
                    ),
                );
                error.hint = Some(format!("deskref open {:?}", owner.app.name));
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
                Some(Qualifier::In(text)) => within = Some(anchor(ctx, app, text)?),
                Some(Qualifier::After(text)) => after = Some(anchor(ctx, app, text)?),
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

fn anchor(ctx: &mut VerbContext<'_>, app: &AppId, text: &str) -> Result<NodeId, VerbError> {
    let result = ctx.engine.search(app, text, None, ctx.deadline);
    let hits = ctx.result(result, Some(app))?;
    let ids: Vec<_> = hits.into_iter().filter_map(|hit| hit.id).collect();
    match ids.as_slice() {
        [] => Err(VerbError::new(
            "locate_scope_not_found",
            format!("no anchor matches {text:?}"),
        )),
        [id] => Ok(*id),
        _ => {
            let mut error = VerbError::new(
                "locate_ambiguous",
                format!("several anchors match {text:?}"),
            );
            error.add_candidates(ctx.session, app, ids);
            Err(error)
        }
    }
}

pub(crate) fn role_name(role: crate::RoleWord) -> Option<String> {
    match serde_json::to_value(role) {
        Ok(serde_json::Value::String(name)) => Some(name),
        _ => None,
    }
}
