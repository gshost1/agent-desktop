use std::{env, fs};

use agent_desktop_core::{Engine, Recording, ReplayEngine, VerbError};

struct NoEngine;

impl Engine for NoEngine {}

pub(crate) fn select() -> Result<Box<dyn Engine>, VerbError> {
    match env::var("DESKREF_ENGINE") {
        Err(env::VarError::NotPresent) => Ok(Box::new(NoEngine)),
        Err(env::VarError::NotUnicode(_)) => {
            Err(VerbError::usage("DESKREF_ENGINE is not valid Unicode"))
        }
        Ok(value) => match value.as_str() {
            "legacy" | "resident" => Err(VerbError::usage(format!(
                "engine {value:?} is not built yet"
            ))),
            value => match value.strip_prefix("replay:") {
                Some(path) => {
                    let source = fs::read_to_string(path).map_err(|error| {
                        VerbError::usage(format!("could not read recording {path:?}: {error}"))
                    })?;
                    let recording = Recording::from_json(&source)
                        .map_err(|error| VerbError::usage(error.message))?;
                    Ok(Box::new(ReplayEngine::new(recording)))
                }
                None => Err(VerbError::usage(format!(
                    "unknown engine {value:?}; expected replay:PATH"
                ))),
            },
        },
    }
}
