use std::path::PathBuf;

use agent_desktop_core::{
    RoleWord, VerbError,
    commands::verbs::{
        scroll_direction::ScrollDirection, snap_options::SnapOptions, target_spec::TargetSpec,
        verb::Verb, wait_spec::WaitSpec,
    },
};
use clap::Subcommand;

use super::{numbers, target};

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    #[command(about = "Open an app or list running apps and their windows")]
    Open {
        #[arg(value_name = "APP")]
        app_name: Option<String>,
        #[arg(long, value_name = "N", value_parser = numbers::positive)]
        window: Option<u32>,
    },
    #[command(about = "Read the current app's view")]
    Snap {
        #[arg(long, value_name = "N", value_parser = numbers::positive)]
        window: Option<u32>,
        #[arg(long, value_name = "N", value_parser = numbers::line)]
        from: Option<u64>,
        #[arg(long, value_name = "N", value_parser = numbers::line)]
        to: Option<u64>,
        #[arg(long, value_name = "N-M", value_parser = numbers::rows)]
        rows: Option<(u32, Option<u32>)>,
        #[arg(long, value_name = "T", num_args = 1..=4)]
        root: Option<Vec<String>>,
        #[arg(long, value_name = "FILE")]
        png: Option<String>,
        #[arg(long, help = "Show the view without a print budget")]
        all: bool,
    },
    #[command(about = "Click a control")]
    Click {
        #[arg(value_name = "T", num_args = 1..=4, required = true)]
        target: Vec<String>,
        #[arg(long)]
        double: bool,
        #[arg(long)]
        right: bool,
    },
    #[command(about = "Replace a control's text")]
    Fill {
        #[arg(value_name = "T TEXT", num_args = 2..=5, required = true)]
        words: Vec<String>,
    },
    #[command(about = "Insert text at the caret")]
    Type {
        #[arg(value_name = "[T] TEXT", num_args = 1..=5, required = true)]
        words: Vec<String>,
    },
    #[command(about = "Select an option")]
    Select {
        #[arg(value_name = "T OPTION", num_args = 2..=5, required = true)]
        words: Vec<String>,
    },
    #[command(about = "Check a control or expand a disclosure")]
    Check {
        #[arg(value_name = "T", num_args = 1..=4, required = true)]
        target: Vec<String>,
    },
    #[command(about = "Uncheck a control or collapse a disclosure")]
    Uncheck {
        #[arg(value_name = "T", num_args = 1..=4, required = true)]
        target: Vec<String>,
    },
    #[command(about = "Send a key or shortcut")]
    Press {
        #[arg(value_name = "KEY", required = true, allow_hyphen_values = true)]
        key: String,
        #[arg(value_name = "T", num_args = 0..=4)]
        target: Vec<String>,
    },
    #[command(about = "Scroll the window or bring a control into view")]
    Scroll {
        #[arg(value_name = "down|up|T", num_args = 1..=4, required = true)]
        target: Vec<String>,
        #[arg(
            long,
            value_name = "TEXT",
            conflicts_with = "to_end",
            allow_hyphen_values = true
        )]
        until: Option<String>,
        #[arg(long)]
        to_end: bool,
    },
    #[command(about = "Find controls and text")]
    Find {
        #[arg(value_name = "TEXT", allow_hyphen_values = true)]
        text: String,
        #[arg(long, value_name = "R", value_parser = target::role)]
        role: Option<RoleWord>,
    },
    #[command(about = "Read all text in a window or target")]
    Read {
        #[arg(value_name = "T", num_args = 0..=4)]
        target: Vec<String>,
    },
    #[command(about = "Wait for text, a window, or a control state", group(clap::ArgGroup::new("condition").required(true).args(["text", "gone", "window", "reference"])))]
    Wait {
        #[arg(long, value_name = "X", allow_hyphen_values = true)]
        text: Option<String>,
        #[arg(long, value_name = "X", allow_hyphen_values = true)]
        gone: Option<String>,
        #[arg(long, value_name = "X", allow_hyphen_values = true)]
        window: Option<String>,
        #[arg(long = "ref", value_name = "T", num_args = 1..=4, requires = "state")]
        reference: Option<Vec<String>>,
        #[arg(long, value_name = "S", requires = "reference")]
        state: Option<String>,
    },
    #[command(about = "Run one known step or read a script of steps from stdin")]
    Do {
        #[arg(value_name = "STEP", num_args = 0.., allow_hyphen_values = true)]
        steps: Vec<String>,
    },
}

impl Command {
    pub(crate) fn verb(self) -> Result<Verb, VerbError> {
        use Command::*;
        Ok(match self {
            Open { app_name, window } => Verb::Open {
                name: app_name.map(target::owned),
                window,
            },
            Snap {
                window,
                from,
                to,
                rows,
                root,
                png,
                all,
            } => {
                numbers::ordered_lines(from, to)?;
                Verb::Snap(SnapOptions {
                    window,
                    from,
                    to,
                    rows,
                    root: root.as_deref().map(target::parse_model).transpose()?,
                    png: png.map(target::owned).map(PathBuf::from),
                    all,
                })
            }
            Click {
                target,
                double,
                right,
            } => Verb::Click {
                target: target::parse(&target)?,
                double,
                right,
            },
            Fill { words } => {
                let (target, text) = value_target(words)?;
                Verb::Fill {
                    target: target::parse(&target)?,
                    text,
                }
            }
            Type { words } => {
                let (target, text) = value_target(words)?;
                Verb::Type {
                    target: optional_target(&target, target::parse)?,
                    text,
                }
            }
            Select { words } => {
                let (target, option) = value_target(words)?;
                Verb::Select {
                    target: target::parse(&target)?,
                    option,
                }
            }
            Check { target } => Verb::Check(target::parse(&target)?),
            Uncheck { target } => Verb::Uncheck(target::parse(&target)?),
            Press { key, target } => Verb::Press {
                key: target::owned(key),
                target: optional_target(&target, target::parse)?,
            },
            Scroll {
                target,
                until,
                to_end,
            } => {
                let direction = match target.as_slice() {
                    [word] if word == "up" => ScrollDirection::Up,
                    [word] if word == "down" => ScrollDirection::Down,
                    [word, scope, label] if word == "down" && scope == "in" => {
                        ScrollDirection::DownIn(target::owned(label.clone()))
                    }
                    [word, scope, label] if word == "up" && scope == "in" => {
                        ScrollDirection::UpIn(target::owned(label.clone()))
                    }
                    _ => ScrollDirection::Into(target::parse_model(&target)?),
                };
                Verb::Scroll {
                    direction,
                    until: until.map(target::owned),
                    to_end,
                }
            }
            Find { text, role } => Verb::Find {
                text: target::owned(text),
                role,
            },
            Read { target } => Verb::Read(optional_target(&target, target::parse_model)?),
            Wait {
                text,
                gone,
                window,
                reference,
                state,
            } => {
                let spec = match (text, gone, window, reference, state) {
                    (Some(text), None, None, None, None) => WaitSpec::Text(target::owned(text)),
                    (None, Some(gone), None, None, None) => WaitSpec::Gone(target::owned(gone)),
                    (None, None, Some(window), None, None) => {
                        WaitSpec::Window(target::owned(window))
                    }
                    (None, None, None, Some(reference), Some(state)) => WaitSpec::State {
                        target: target::parse(&reference)?,
                        state: target::owned(state),
                    },
                    _ => return Err(VerbError::usage("specify one wait condition")),
                };
                Verb::Wait(spec)
            }
            Do { .. } => Verb::Do(Vec::new()),
        })
    }
}

fn optional_target(
    words: &[String],
    parse: fn(&[String]) -> Result<TargetSpec, VerbError>,
) -> Result<Option<TargetSpec>, VerbError> {
    (!words.is_empty()).then(|| parse(words)).transpose()
}

fn value_target(mut words: Vec<String>) -> Result<(Vec<String>, String), VerbError> {
    let value = words
        .pop()
        .ok_or_else(|| VerbError::usage("expected a text or option argument"))?;
    Ok((words, target::owned(value)))
}
