use super::live_app::LiveApp;
use crate::snapshot::{SnapshotResult, build_for_owners, surface_target};
use crate::{
    Deadline, EngineError, PlatformAdapter, SnapshotOwner, SnapshotSurface, TreeOptions, WindowInfo,
};

pub(super) fn read(
    adapter: &dyn PlatformAdapter,
    app: &LiveApp,
    deadline: Deadline,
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
        ..TreeOptions::default()
    };
    match build_for_owners(adapter, &options, vec![owner], deadline) {
        Ok(result) => Ok(Some(result)),
        Err(error) if surface_target::is_confirmed_surface_absence(&error, surface) => Ok(None),
        Err(error) => Err(error.into_adapter_error().into()),
    }
}
