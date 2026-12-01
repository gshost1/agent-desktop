use super::{action_for, legacy_engine::LegacyEngine, window_inventory};
use crate::{AppId, Deadline, EngineError, NodeId, PlatformAdapter, ScreenshotTarget};

impl<A: PlatformAdapter + Send + Sync> LegacyEngine<A> {
    pub(super) fn capture(
        &self,
        app: &AppId,
        node: Option<NodeId>,
        deadline: Deadline,
    ) -> Result<Vec<u8>, EngineError> {
        self.with_state(app, deadline, |live, state, _| {
            let infos = window_inventory::list(&self.adapter, &live.info, deadline)?;
            let window = match node {
                Some(id) => {
                    let Some(window_id) = state.window_id(id) else {
                        action_for::entry(state, id)?;
                        return Err(action_for::unsupported(
                            "Element screenshot capture is not supported",
                        ));
                    };
                    infos.into_iter().find(|info| info.id == window_id)
                }
                None => infos
                    .iter()
                    .find(|info| info.state.is_focused)
                    .cloned()
                    .or_else(|| infos.into_iter().next()),
            }
            .ok_or_else(window_inventory::missing_window)?;
            live.verify(&self.adapter, deadline)?;
            let image = match self.adapter.screenshot_window_frame(&window, deadline) {
                Err(error) if error.is_default_not_supported("screenshot_window_frame") => self
                    .adapter
                    .screenshot(ScreenshotTarget::ExactWindow(window), deadline)?,
                result => result?,
            };
            live.verify(&self.adapter, deadline)?;
            Ok(image.data)
        })
    }
}
