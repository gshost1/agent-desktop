use super::window_inventory;
use crate::locator::live_locator::DeferredRowScan;
use crate::{AppModel, EngineError, NodeId, WindowSummary};
use std::sync::Arc;

#[derive(Clone)]
pub(super) enum WindowRead<'a> {
    One(Option<NodeId>),
    ForAction {
        window: Option<NodeId>,
        needs_menubar: bool,
        scan: Option<Arc<DeferredRowScan>>,
    },
    ForLocate {
        window: Option<NodeId>,
        scan: Option<Arc<DeferredRowScan>>,
    },
    Observation(Option<NodeId>),
    OnScreen,
    OnScreenForAction,
    AfterAction {
        target: Option<NodeId>,
        before: &'a AppModel,
        final_read: bool,
    },
}

impl WindowRead<'_> {
    pub(super) fn select(
        self,
        summaries: &[WindowSummary],
    ) -> Result<Vec<&WindowSummary>, EngineError> {
        match self {
            Self::One(window) | Self::Observation(window) => {
                Ok(window_inventory::select(summaries, window)?
                    .into_iter()
                    .collect())
            }
            Self::ForAction { window, .. } | Self::ForLocate { window, .. } => {
                Ok(window_inventory::select(summaries, window)?
                    .into_iter()
                    .collect())
            }
            Self::OnScreen | Self::OnScreenForAction => Ok(summaries
                .iter()
                .filter(|summary| summary.on_screen)
                .collect()),
            Self::AfterAction { target, before, .. } => {
                let target = target.filter(|id| summaries.iter().any(|summary| summary.id == *id));
                let primary =
                    window_inventory::select(summaries, target)?.map(|summary| summary.id);
                Ok(summaries
                    .iter()
                    .filter(|summary| {
                        Some(summary.id) == primary
                            || summary.focused
                            || !before.windows.iter().any(|window| window.id == summary.id)
                    })
                    .collect())
            }
        }
    }
}

impl WindowRead<'_> {
    pub(super) fn needs_menubar(self) -> bool {
        match self {
            Self::Observation(_) | Self::One(_) | Self::ForLocate { .. } | Self::OnScreen => true,
            Self::OnScreenForAction => false,
            Self::ForAction { needs_menubar, .. } => needs_menubar,
            Self::AfterAction { .. } => false,
        }
    }
}

impl WindowRead<'_> {
    pub(super) fn deferred_scan(&self) -> Option<Arc<DeferredRowScan>> {
        match self {
            Self::ForAction { scan, .. } | Self::ForLocate { scan, .. } => scan.clone(),
            _ => None,
        }
    }
}
