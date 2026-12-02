use super::{app_state::LegacyAppState, live_app::LiveApp, locate, locate_read, read_window};
use crate::{AppModel, Deadline, EngineError, PlatformAdapter, RefusalCode, Target};

pub(super) fn refresh_target(
    adapter: &dyn PlatformAdapter,
    live: &LiveApp,
    state: &mut LegacyAppState,
    target: &Target,
    deadline: Deadline,
) -> Result<AppModel, EngineError> {
    match target {
        Target::Id { id } => {
            if !state.table.knows(*id) {
                return Err(locate::stale());
            }
            let window = state.window_for_node(*id);
            read_window::refresh(adapter, live, state, window, deadline).map_err(|error| {
                if error.code == RefusalCode::WindowNotFound {
                    locate::stale()
                } else {
                    error
                }
            })
        }
        Target::Locate { locator } => locate_read::refresh(adapter, live, state, locator, deadline),
        Target::Block { .. } => {
            let window = state
                .history
                .latest()
                .and_then(|model| locate::window_hint(model, &state.descriptions, target));
            read_window::refresh_or_default(adapter, live, state, window, deadline)
        }
    }
}
