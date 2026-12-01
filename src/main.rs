mod cli;
mod cli_args;
mod dispatch;

use std::{env, io, process::ExitCode};

use agent_desktop_core::{Reply, VerbError};
use clap::{Parser, error::ErrorKind};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.is_empty() {
        print!("{}", cli::USAGE);
        return ExitCode::SUCCESS;
    }
    if args.as_slice() == ["help", "more"] {
        print!("{}", cli::MORE);
        return ExitCode::SUCCESS;
    }

    let (command, json) = cli::error_context(&args);
    let args = match cli::Cli::try_parse_from(
        std::iter::once("deskref".into()).chain(cli::text_args(&args, command)),
    ) {
        Ok(args) => args,
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            print!("{error}");
            return ExitCode::SUCCESS;
        }
        Err(error) => return emit_error(command, json, &cli::usage_error(error)),
    };
    let verb = match cli::verb(args.command, io::stdin().lock()) {
        Ok(verb) => verb,
        Err(error) => return emit_error(command, args.json, &error),
    };
    let session = args.session.or_else(|| env::var("DESKREF_SESSION").ok());
    let name = verb.name();
    match dispatch::execute(
        verb,
        args.app.as_deref(),
        session.as_deref(),
        args.timeout,
        args.pointer,
    ) {
        Ok(mut reply) => emit_reply(name, args.json, &mut reply, args.timeout.is_some()),
        Err(error) => emit_error(name, args.json, &error),
    }
}

fn emit_reply(command: &str, json: bool, reply: &mut Reply, caller_deadline: bool) -> ExitCode {
    reply.set_caller_deadline(caller_deadline);
    if json {
        println!("{}", reply.json_line(command));
    } else if let Some(text) = reply.text() {
        print!("{text}");
    } else {
        let envelope = reply.envelope(command);
        println!("{envelope:#}");
        if let Some(error) = reply.error() {
            error_line(error);
        }
    }
    reply
        .error()
        .map_or(ExitCode::SUCCESS, |error| error.exit_code().into())
}

fn emit_error(command: &str, json: bool, error: &VerbError) -> ExitCode {
    if json {
        println!("{}", Reply::error_envelope(command, error));
    } else {
        error_line(error);
    }
    error.exit_code().into()
}

fn error_line(error: &VerbError) {
    eprintln!("error {}: {}", error.code, error.message);
    if let Some(hint) = &error.hint {
        eprintln!("hint: {hint}");
    }
}
