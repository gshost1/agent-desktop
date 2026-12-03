use agent_desktop_core::{VerbError, commands::verbs::verb::Verb};
use clap::Subcommand;

use crate::cli_args::{command::Command, target};

#[derive(Debug, Subcommand)]
pub(crate) enum StepCommand {
    Note {
        #[arg(value_name = "TEXT", required_unless_present = "clear")]
        text: Option<String>,
        #[arg(long, conflicts_with = "text")]
        clear: bool,
    },
    Hover {
        #[arg(value_name = "T", num_args = 1..=4, required = true)]
        target: Vec<String>,
    },
    Focus {
        #[arg(value_name = "T", num_args = 1..=4, required = true)]
        target: Vec<String>,
    },
    Drag {
        #[arg(value_name = "T to T2", num_args = 3..=9, required = true)]
        words: Vec<String>,
    },
    #[command(flatten)]
    Command(Command),
}

impl StepCommand {
    pub(crate) fn verb(self) -> Result<Verb, VerbError> {
        match self {
            Self::Note { clear, text } => Ok(Verb::Note(if clear {
                None
            } else {
                text.map(target::owned)
            })),
            Self::Hover { target } => Ok(Verb::Hover(target::parse(&target)?)),
            Self::Focus { target } => Ok(Verb::Focus(target::parse(&target)?)),
            Self::Drag { words } => {
                let positions: Vec<_> = words
                    .iter()
                    .enumerate()
                    .filter_map(|(index, word)| (word == "to").then_some(index))
                    .collect();
                let [index] = positions.as_slice() else {
                    return Err(VerbError::usage("expected drag T to T2"));
                };
                Ok(Verb::Drag {
                    from: target::parse(&words[..*index])?,
                    to: target::parse(&words[*index + 1..])?,
                })
            }
            Self::Command(Command::Do { .. }) => {
                Err(VerbError::usage("do cannot be used inside do"))
            }
            Self::Command(command) => command.verb(),
        }
    }
}
