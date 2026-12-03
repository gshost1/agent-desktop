use crate::{AppId, RoleWord, Target, VerbError, view::render::literal};

use super::{context::VerbContext, model_target, target, target_spec::TargetSpec};

#[derive(Clone, Copy)]
pub(crate) enum ControlKind {
    Select,
    Check { checked: bool },
}

impl ControlKind {
    fn verb(self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::Check { checked: true } => "check",
            Self::Check { checked: false } => "uncheck",
        }
    }

    fn accepts(self, role: RoleWord) -> bool {
        match self {
            Self::Select => role == RoleWord::Select,
            Self::Check { .. } => matches!(
                role,
                RoleWord::Checkbox
                    | RoleWord::Switch
                    | RoleWord::Menuitem
                    | RoleWord::Disclosure
                    | RoleWord::Row
            ),
        }
    }

    fn refusal(self, role: RoleWord) -> VerbError {
        let verb = self.verb();
        let message = match self {
            Self::Select => format!(
                "{verb} takes a select, not {} {}",
                article(role),
                kind_name(role)
            ),
            Self::Check { .. } => format!(
                "{verb} takes a checkbox, switch, menu item, disclosure or row, not {} {}",
                article(role),
                kind_name(role)
            ),
        };
        VerbError::new("target_kind", message)
    }
}

pub(crate) fn resolve_control(
    ctx: &mut VerbContext<'_>,
    spec: &TargetSpec,
    kind: ControlKind,
) -> Result<(AppId, Target, RoleWord), VerbError> {
    if matches!(spec, TargetSpec::Menu(_)) {
        return Err(VerbError::new(
            "target_kind",
            format!("{} takes a control, not a menu path", kind.verb()),
        ));
    }
    if let TargetSpec::Name {
        role: Some(role), ..
    } = spec
        && !kind.accepts(*role)
    {
        return Err(kind.refusal(*role));
    }
    target::validate_ref(ctx, Some(spec))?;
    let app = ctx.current_app()?;
    let resolved = target::resolve(ctx, &app, spec)?;
    let id = model_target::node_id(ctx, &app, resolved.clone())?;
    let result = ctx.engine.model(&app, Some(id), ctx.deadline);
    let model = ctx.result(result, Some(&app))?;
    let Some(control) = model_target::control_at(&model, id) else {
        return Err(missing_control(ctx, spec));
    };
    let role = control.role;
    if !kind.accepts(role) || (role == RoleWord::Menuitem && !checkable_menuitem(control)) {
        return Err(kind.refusal(role));
    }
    Ok((app, Target::Id { id }, role))
}

fn missing_control(ctx: &mut VerbContext<'_>, spec: &TargetSpec) -> VerbError {
    if let TargetSpec::Ref(text) = spec
        && let Some(number) = crate::RefNumber::parse(text)
    {
        return target::stale(ctx, number);
    }
    let target = match spec {
        TargetSpec::Ref(text) => text.clone(),
        TargetSpec::Name { name, role, .. } => {
            let name = literal::quote(&literal::one_line(name));
            match role.and_then(target::role_name) {
                Some(role) => format!("{role} {name}"),
                None => name,
            }
        }
        TargetSpec::Menu(segments) => literal::quote(&segments.join(" > ")),
    };
    let mut error = VerbError::new("locate_not_found", format!("no control matches {target}"));
    error.hint = Some("deskref snap".into());
    error
}

fn checkable_menuitem(control: &crate::Control) -> bool {
    control
        .state
        .states
        .iter()
        .any(|state| matches!(state.as_str(), "checked" | "mixed" | "indeterminate"))
        || control.value.as_deref().is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "1" | "false" | "true" | "off" | "on" | "unchecked" | "checked"
            )
        })
        || control.state.actions.iter().any(|action| {
            matches!(
                action.to_ascii_lowercase().as_str(),
                "toggle" | "check" | "uncheck"
            )
        })
}

fn kind_name(role: RoleWord) -> &'static str {
    match role {
        RoleWord::Button => "button",
        RoleWord::Link => "link",
        RoleWord::Textbox => "textbox",
        RoleWord::Checkbox => "checkbox",
        RoleWord::Switch => "switch",
        RoleWord::Radio => "radio",
        RoleWord::Select => "select",
        RoleWord::Slider => "slider",
        RoleWord::Stepper => "stepper",
        RoleWord::Tab => "tab",
        RoleWord::Row => "row",
        RoleWord::Cell => "cell",
        RoleWord::Menuitem => "menu item",
        RoleWord::Disclosure => "disclosure",
        RoleWord::Item => "item",
    }
}

fn article(role: RoleWord) -> &'static str {
    match role {
        RoleWord::Item => "an",
        _ => "a",
    }
}

#[cfg(test)]
#[path = "kind_check_tests.rs"]
mod tests;
