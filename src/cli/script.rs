use agent_desktop_core::{VerbError, commands::verbs::step::Step};
use clap::Parser;

use super::{error_context, lexer, step_command::StepCommand, text_args, usage_error};
use crate::cli_args::target;

#[derive(Parser)]
#[command(name = "deskref", disable_help_subcommand = true)]
struct StepArgs {
    #[arg(long, global = true, value_name = "A")]
    app: Option<String>,
    #[command(subcommand)]
    command: StepCommand,
}

pub(crate) fn parse(input: &str) -> Result<Vec<Step>, VerbError> {
    input
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let number = index + 1;
            Some(
                step(line, number)
                    .map_err(|error| VerbError::usage(format!("line {number}: {}", error.message))),
            )
        })
        .collect()
}

fn step(source: &str, line: usize) -> Result<Step, VerbError> {
    step_words(lexer::words(source)?, line)
}

pub(crate) fn step_words(words: Vec<String>, line: usize) -> Result<Step, VerbError> {
    let (command, _) = error_context(&words);
    let args = StepArgs::try_parse_from(
        std::iter::once("deskref".into()).chain(text_args(&words, command)),
    )
    .map_err(usage_error)?;
    Ok(Step {
        line,
        app: args.app.map(target::owned),
        verb: args.command.verb()?,
    })
}
