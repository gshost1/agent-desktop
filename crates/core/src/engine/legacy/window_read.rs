use super::window_inventory;
use crate::{AppModel, EngineError, NodeId, WindowSummary};

#[derive(Clone, Copy)]
pub(super) enum WindowRead<'a> {
    One(Option<NodeId>),
    ForAction {
        window: Option<NodeId>,
        needs_menubar: bool,
    },
    Observation(Option<NodeId>),
    OnScreen,
    OnScreenForAction,
    AfterAction {
        target: Option<NodeId>,
        before: &'a AppModel,
        final_read: bool,
        leave_rows_unread: bool,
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
            Self::ForAction { window, .. } => Ok(window_inventory::select(summaries, window)?
                .into_iter()
                .collect()),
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
    pub(super) fn leaves_rows_unread(self) -> bool {
        matches!(
            self,
            Self::AfterAction {
                final_read: false,
                leave_rows_unread: true,
                ..
            }
        )
    }

    pub(super) fn needs_menubar(self) -> bool {
        match self {
            Self::Observation(_) | Self::One(_) | Self::OnScreen => true,
            Self::OnScreenForAction => false,
            Self::ForAction { needs_menubar, .. } => needs_menubar,
            Self::AfterAction { .. } => false,
        }
    }
}
