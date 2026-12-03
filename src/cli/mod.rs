mod lexer;
mod script;
mod step_command;

use std::ffi::{OsStr, OsString};
use std::io::Read;

use agent_desktop_core::{VerbError, commands::verbs::verb::Verb};
use clap::Parser;

use crate::cli_args::command::Command;
use crate::cli_args::target::QUOTED;

pub(crate) const USAGE: &str = include_str!("usage.txt");

pub(crate) const MORE: &str = concat!(
    "click T --double       Double-click a control.\n",
    "click T --right        Right-click a control.\n",
    "do                     Extra steps: hover T, focus T, drag T to T2.\n",
    "snap --png FILE        Save a screenshot.\n",
    "--json                 Print a JSON reply.\n",
    "--timeout MS           Set the command deadline in milliseconds.\n",
    "--session ID           Select a session (or set DESKREF_SESSION).\n",
    "--pointer              Let this command move the real pointer (or set DESKREF_POINTER=1).\n",
);

#[derive(Debug, Parser)]
#[command(
    name = "deskref",
    version,
    about = "Use Mac apps through their accessibility tree"
)]
pub(crate) struct Cli {
    #[arg(long, global = true)]
    pub json: bool,
    #[arg(long, global = true, value_name = "MS")]
    pub timeout: Option<u64>,
    #[arg(long, global = true, value_name = "ID")]
    pub session: Option<String>,
    #[arg(long, global = true, value_name = "A")]
    pub app: Option<String>,
    #[arg(long, global = true)]
    pub pointer: bool,
    #[command(subcommand)]
    pub command: Command,
}

pub(crate) fn usage_error(error: clap::Error) -> VerbError {
    let text = error.to_string();
    let message = text.split("\n\n").next().unwrap_or(&text);
    VerbError::usage(message.strip_prefix("error: ").unwrap_or(message).trim())
}

pub(crate) fn parse(args: Vec<OsString>) -> Result<Cli, clap::Error> {
    let args = lift_do_globals(&args);
    let (command, _) = error_context(&args);
    Cli::try_parse_from(std::iter::once("deskref".into()).chain(text_args(&args, command)))
}

pub(crate) fn verb(command: Command, mut stdin: impl Read) -> Result<Verb, VerbError> {
    match command {
        Command::Do { steps } if steps.is_empty() => {
            let mut input = String::new();
            stdin
                .read_to_string(&mut input)
                .map_err(|error| VerbError::usage(format!("could not read steps: {error}")))?;
            Ok(Verb::Do(script::parse(&input)?))
        }
        Command::Do { steps } => script::step_words(steps, 1).map(|step| Verb::Do(vec![step])),
        command => command.verb(),
    }
}

fn lift_do_globals(args: &[OsString]) -> Vec<OsString> {
    let Some(position) = do_position(args) else {
        return args.to_vec();
    };
    let mut lifted = Vec::new();
    let mut rest = Vec::new();
    let mut index = position + 1;
    while index < args.len() {
        let arg = &args[index];
        let Some(word) = arg.to_str() else {
            rest.push(arg.clone());
            index += 1;
            continue;
        };
        if matches!(word, "--json" | "--pointer")
            || word.starts_with("--timeout=")
            || word.starts_with("--session=")
            || word.starts_with("--app=")
        {
            lifted.push(arg.clone());
        } else if matches!(word, "--timeout" | "--session" | "--app") && index + 1 < args.len() {
            lifted.push(arg.clone());
            index += 1;
            lifted.push(args[index].clone());
        } else {
            rest.push(arg.clone());
        }
        index += 1;
    }
    args[..position]
        .iter()
        .cloned()
        .chain(lifted)
        .chain(std::iter::once(args[position].clone()))
        .chain(rest)
        .collect()
}

fn do_position(args: &[OsString]) -> Option<usize> {
    let mut skip = false;
    for (index, arg) in args.iter().enumerate() {
        let Some(word) = arg.to_str() else { continue };
        if skip {
            skip = false;
        } else if word == "--" {
            return None;
        } else if matches!(word, "--timeout" | "--session" | "--app") {
            skip = true;
        } else if !word.starts_with('-') {
            return (word == "do").then_some(index);
        }
    }
    None
}

/// Clap's variadic positionals consume known flags after the first value when hyphens are allowed.
pub(crate) fn text_args<'a>(
    args: &'a [impl AsRef<OsStr>],
    command: &str,
) -> impl Iterator<Item = OsString> + 'a {
    let mut protect = matches!(command, "fill" | "type" | "select");
    let mut option_value = false;
    args.iter().map(move |arg| {
        let arg = arg.as_ref();
        if !protect || std::mem::take(&mut option_value) {
            return arg.to_owned();
        }
        let Some(word) = arg.to_str() else {
            return arg.to_owned();
        };
        match word.split('=').next().unwrap_or(word) {
            "--" if word == "--" => protect = false,
            "--app" | "--session" | "--timeout" => option_value = !word.contains('='),
            "--json" | "--pointer" | "--help" | "--version" | "-h" | "-V" | "-" => {}
            _ if word.starts_with('-') => return format!("{QUOTED}{word}").into(),
            _ => {}
        }
        arg.to_owned()
    })
}

pub(crate) fn error_context(args: &[impl AsRef<OsStr>]) -> (&str, bool) {
    let mut command = "";
    let mut json = false;
    let mut skip = false;
    for arg in args.iter().map(AsRef::as_ref) {
        let Some(arg) = arg.to_str() else { continue };
        if skip {
            skip = false;
        } else if arg == "--" {
            break;
        } else if arg == "--json" {
            json = true;
        } else if matches!(arg, "--timeout" | "--session" | "--app") {
            skip = true;
        } else if !arg.starts_with('-') && command.is_empty() {
            command = arg;
        }
    }
    (command, json)
}

#[cfg(test)]
#[path = "parser_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "parser_do_tests.rs"]
mod do_tests;
