use std::path::PathBuf;

/// The deskref state root: `DESKREF_HOME` when it is an absolute path, else `~/.deskref`; `None` when neither is known.
/// Sessions, the engine's own state and the resident process all live under it, so one variable moves all of them.
pub(crate) fn deskref_root() -> Option<PathBuf> {
    resolve_root(
        configured_root(std::env::var_os("DESKREF_HOME")),
        crate::refs::home_dir,
    )
}

/// An empty or relative `DESKREF_HOME` counts as unset, so the root never depends on the working directory.
pub(crate) fn configured_root(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

pub(crate) fn resolve_root(
    configured: Option<PathBuf>,
    home: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    configured.or_else(|| home().map(|path| path.join(".deskref")))
}

#[cfg(test)]
#[path = "deskref_root_tests.rs"]
mod tests;
