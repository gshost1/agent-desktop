use std::{env, ffi::OsString, fs};

use agent_desktop_core::{Engine, Recording, ReplayEngine, VerbError};

#[cfg(not(target_os = "macos"))]
struct NoEngine;

#[cfg(not(target_os = "macos"))]
impl Engine for NoEngine {}

/// The engine for this platform: `LegacyEngine` over the macOS adapter; elsewhere every call is
/// `platform_not_supported`.
#[cfg(target_os = "macos")]
fn platform_engine(pointer_input: bool) -> Box<dyn Engine> {
    Box::new(
        agent_desktop_core::LegacyEngine::new(agent_desktop_macos::MacOSAdapter::new())
            .with_pointer_input(pointer_input),
    )
}

#[cfg(not(target_os = "macos"))]
fn platform_engine(_pointer_input: bool) -> Box<dyn Engine> {
    Box::new(NoEngine)
}

/// Whether this command may move the real pointer: `--pointer`, or `DESKREF_POINTER=1`.
/// `DESKREF_POINTER` set to anything other than `1`, `0` or empty is a usage error, so a typo never
/// silently keeps the pointer locked or unlocked.
pub(crate) fn pointer_allowed(flag: bool, value: Option<OsString>) -> Result<bool, VerbError> {
    let Some(value) = value else {
        return Ok(flag);
    };
    match value.to_str() {
        Some("1") => Ok(true),
        Some("0" | "") => Ok(flag),
        _ => Err(VerbError::usage(format!(
            "DESKREF_POINTER is {value:?}; expected 1 or 0"
        ))),
    }
}

pub(crate) fn select(pointer_input: bool) -> Result<Box<dyn Engine>, VerbError> {
    match env::var("DESKREF_ENGINE") {
        Err(env::VarError::NotPresent) => Ok(platform_engine(pointer_input)),
        Err(env::VarError::NotUnicode(_)) => {
            Err(VerbError::usage("DESKREF_ENGINE is not valid Unicode"))
        }
        Ok(value) => match value.as_str() {
            "legacy" => Ok(platform_engine(pointer_input)),
            "resident" => Err(VerbError::usage(format!(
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
                    "unknown engine {value:?}; expected legacy or replay:PATH"
                ))),
            },
        },
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
