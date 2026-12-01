use super::{live_app::LiveApp, read_retry};
use crate::snapshot::{SnapshotResult, build_for_owners, surface_target};
use crate::{
    Deadline, EngineError, PlatformAdapter, SnapshotOwner, SnapshotSurface, TreeOptions, WindowInfo,
};

pub(super) fn read(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    deadline: Deadline,
    force_renderer_accessibility: bool,
) -> Result<Option<SnapshotResult>, EngineError> {
    let surface = SnapshotSurface::Menubar;
    if !adapter.supported_surfaces().contains(&surface) {
        return Ok(None);
    }
    let owner = if adapter.is_application_surface(surface) {
        SnapshotOwner::Application(app.info.clone())
    } else {
        SnapshotOwner::Window(WindowInfo::for_process(&app.info))
    };
    let options = TreeOptions {
        surface,
        max_depth: 2,
        force_renderer_accessibility,
        ..TreeOptions::default()
    };
    Ok(read_retry::until(
        deadline,
        "menubar_retry",
        |attempt| match build_for_owners(adapter, &options, vec![owner.clone()], attempt) {
            Ok(result) => Ok(Some(result)),
            Err(error) if surface_target::is_confirmed_surface_absence(&error, surface) => Ok(None),
            Err(error) => Err(error.into_adapter_error()),
        },
    )?)
}
