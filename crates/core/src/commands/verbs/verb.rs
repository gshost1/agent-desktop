use crate::{Reply, RoleWord, VerbError, view::render::header};

use super::{
    check, click, context::VerbContext, do_steps, drag, fill, find, focus, hover, note, open,
    press, read, scroll, scroll_direction::ScrollDirection, select, snap,
    snap_options::SnapOptions, step::Step, target_spec::TargetSpec, type_text, uncheck, wait,
    wait_spec::WaitSpec,
};

#[derive(Debug)]
pub enum Verb {
    Open {
        name: Option<String>,
        window: Option<u32>,
    },
    Snap(SnapOptions),
    Click {
        target: TargetSpec,
        double: bool,
        right: bool,
    },
    Fill {
        target: TargetSpec,
        text: String,
    },
    Type {
        target: Option<TargetSpec>,
        text: String,
    },
    Select {
        target: TargetSpec,
        option: String,
    },
    Check(TargetSpec),
    Uncheck(TargetSpec),
    Press {
        key: String,
        target: Option<TargetSpec>,
    },
    Scroll {
        direction: ScrollDirection,
        until: Option<String>,
        to_end: bool,
    },
    Find {
        text: String,
        role: Option<RoleWord>,
    },
    Read(Option<TargetSpec>),
    Wait(WaitSpec),
    Do(Vec<Step>),
    Note(Option<String>),
    Hover(TargetSpec),
    Focus(TargetSpec),
    Drag {
        from: TargetSpec,
        to: TargetSpec,
    },
}

impl Verb {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Open { .. } => "open",
            Self::Snap(_) => "snap",
            Self::Click { .. } => "click",
            Self::Fill { .. } => "fill",
            Self::Type { .. } => "type",
            Self::Select { .. } => "select",
            Self::Check(_) => "check",
            Self::Uncheck(_) => "uncheck",
            Self::Press { .. } => "press",
            Self::Scroll { .. } => "scroll",
            Self::Find { .. } => "find",
            Self::Read(_) => "read",
            Self::Wait(_) => "wait",
            Self::Do(_) => "do",
            Self::Note(_) => "note",
            Self::Hover(_) => "hover",
            Self::Focus(_) => "focus",
            Self::Drag { .. } => "drag",
        }
    }

    pub fn execute(self, ctx: &mut VerbContext<'_>) -> Result<Reply, VerbError> {
        let verb_name = self.name();
        let result = match self {
            Self::Open { name, window } => open::execute(ctx, name.as_deref(), window),
            Self::Snap(options) => snap::execute(ctx, options),
            Self::Click {
                target,
                double,
                right,
            } => click::execute(ctx, &target, double, right),
            Self::Fill { target, text } => fill::execute(ctx, &target, text),
            Self::Type { target, text } => type_text::execute(ctx, target.as_ref(), text),
            Self::Select { target, option } => select::execute(ctx, &target, option),
            Self::Check(target) => check::execute(ctx, &target),
            Self::Uncheck(target) => uncheck::execute(ctx, &target),
            Self::Press { key, target } => press::execute(ctx, key, target.as_ref()),
            Self::Scroll {
                direction,
                until,
                to_end,
            } => scroll::execute(ctx, &direction, until.as_deref(), to_end),
            Self::Find { text, role } => find::execute(ctx, &text, role),
            Self::Read(target) => read::execute(ctx, target.as_ref()),
            Self::Wait(spec) => wait::execute(ctx, spec),
            Self::Do(steps) => do_steps::execute(ctx, steps),
            Self::Note(text) => note::execute(ctx, text.as_deref()),
            Self::Hover(target) => hover::execute(ctx, &target),
            Self::Focus(target) => focus::execute(ctx, &target),
            Self::Drag { from, to } => drag::execute(ctx, &from, &to),
        };
        result.map_err(|mut error| {
            error.pin_to_verb(verb_name);
            error.set_notes(header::render_notes(&ctx.session.notes()));
            error
        })
    }
}
