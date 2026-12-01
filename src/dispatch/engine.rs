use std::{env, fs};

use agent_desktop_core::{Engine, Recording, ReplayEngine, VerbError};

#[cfg(not(target_os = "macos"))]
struct NoEngine;

#[cfg(not(target_os = "macos"))]
impl Engine for NoEngine {}

/// The engine for this platform: `LegacyEngine` over the macOS adapter; elsewhere every call is
/// `platform_not_supported`.
#[cfg(target_os = "macos")]
fn platform_engine() -> Box<dyn Engine> {
    Box::new(agent_desktop_core::LegacyEngine::new(
        agent_desktop_macos::MacOSAdapter::new(),
    ))
}

#[cfg(not(target_os = "macos"))]
fn platform_engine() -> Box<dyn Engine> {
    Box::new(NoEngine)
}

pub(crate) fn select() -> Result<Box<dyn Engine>, VerbError> {
    match env::var("DESKREF_ENGINE") {
        Err(env::VarError::NotPresent) => Ok(platform_engine()),
        Err(env::VarError::NotUnicode(_)) => {
            Err(VerbError::usage("DESKREF_ENGINE is not valid Unicode"))
        }
        Ok(value) => match value.as_str() {
            "legacy" => Ok(platform_engine()),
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
