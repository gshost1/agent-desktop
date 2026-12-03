use std::sync::Arc;

use crate::{
    AdapterError, Deadline, ErrorCode, adapter::TreeOptions, locator::LocatorQuery,
    snapshot::snapshot_surface::SnapshotSurface,
};

use super::{
    DeferredRowScan, EvidenceRequirements, LocatorResolveRequest, ObservationBudget,
    evidence_plan::EvidencePlan,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservationRequest {
    pub deadline: Deadline,
    pub max_raw_depth: u8,
    pub max_logical_depth: u8,
    pub surface: SnapshotSurface,
    evidence_plan: EvidencePlan,
    pub budget: ObservationBudget,
    pub observation_mode: ObservationMode,
}

/// The observation-mode sub-struct: shallow-traversal and renderer-
/// accessibility handling for a web-wrapped target. The Windows adapter reads
/// `force_renderer_accessibility` to decide whether a still-thin post-settle
/// tree demands the `--force-renderer-accessibility` guidance or a bare tree
/// back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ObservationMode {
    /// Collect scroll evidence for the snapshot's contents index.
    pub contents_index: bool,
    /// Shallow overview traversal: `max_logical_depth` is clamped to 3 and
    /// truncated containers are annotated with `children_count` rather than
    /// descended into.
    pub skeleton: bool,
    /// The caller will pass Chromium's `--force-renderer-accessibility`
    /// (via the `--force-electron-a11y` CLI flag), so the adapter should not
    /// guess at guidance; it returns the tree it observed.
    pub force_renderer_accessibility: bool,
    /// The read only resolves a saved ref: it needs identity evidence and the
    /// child structure, never geometry or actions, so an adapter may skip them.
    pub identity_only: bool,
    /// Leave the rows of list and table containers unread, and mark the tree
    /// when they are the only part it did not read. Only a platform that reads
    /// rows after the rest of the tree honors it.
    pub leave_rows_unread: bool,
    /// Read text content for a search, rather than only control values.
    pub text_content: bool,
    /// Locator evidence a deferred-row scan must prove before rows may stay
    /// only partially hydrated.
    pub deferred_scan: Option<Arc<DeferredRowScan>>,
}

impl ObservationRequest {
    pub fn validate(self) -> Result<Self, AdapterError> {
        self.budget.validate()?;
        if !(1..=50).contains(&self.max_raw_depth) {
            return Err(AdapterError::new(
                ErrorCode::InvalidArgs,
                "max_raw_depth must be between 1 and 50",
            ));
        }
        if self.max_logical_depth > self.max_raw_depth {
            return Err(AdapterError::new(
                ErrorCode::InvalidArgs,
                format!(
                    "max depth {} exceeds the supported maximum of {}",
                    self.max_logical_depth, self.max_raw_depth
                ),
            )
            .with_suggestion(format!(
                "Use a max depth of {} or less, or drill into a subtree with snapshot --root <ref>",
                self.max_raw_depth
            )));
        }
        if self.observation_mode.skeleton && self.max_logical_depth > 3 {
            return Err(AdapterError::new(
                ErrorCode::InvalidArgs,
                "skeleton observations support a maximum logical depth of 3",
            ));
        }
        self.evidence_plan.validate()?;
        Ok(self)
    }

    pub fn snapshot(options: &TreeOptions, deadline: Deadline) -> Self {
        Self {
            deadline,
            max_raw_depth: 50,
            max_logical_depth: Self::snapshot_logical_depth(options),
            surface: options.surface,
            evidence_plan: EvidencePlan::uniform(EvidenceRequirements::snapshot()),
            budget: ObservationBudget::default(),
            observation_mode: ObservationMode {
                contents_index: true,
                skeleton: options.skeleton,
                force_renderer_accessibility: options.force_renderer_accessibility,
                identity_only: false,
                leave_rows_unread: false,
                text_content: false,
                deferred_scan: None,
            },
        }
    }

    /// The logical depth a snapshot request presents for these options: a
    /// skeleton is an overview, so it never presents more than three levels.
    pub fn snapshot_logical_depth(options: &TreeOptions) -> u8 {
        if options.skeleton {
            options.max_depth.min(3)
        } else {
            options.max_depth
        }
    }

    pub fn locator(
        query: &LocatorQuery,
        request: &LocatorResolveRequest,
        deadline: Deadline,
    ) -> Self {
        Self {
            deadline,
            max_raw_depth: request.max_raw_depth,
            max_logical_depth: request.max_raw_depth,
            surface: SnapshotSurface::Window,
            evidence_plan: EvidencePlan::uniform(EvidenceRequirements::locator(query, request)),
            budget: ObservationBudget::default(),
            observation_mode: ObservationMode {
                text_content: reads_text_content(query),
                ..ObservationMode::default()
            },
        }
    }

    pub(crate) fn reading_rows(mut self, rows: super::RowReading) -> Self {
        self.observation_mode.leave_rows_unread = rows == super::RowReading::LeaveUnread;
        self
    }

    pub(crate) fn scanning_deferred_rows(mut self, scan: Option<Arc<DeferredRowScan>>) -> Self {
        self.observation_mode.deferred_scan = scan;
        self
    }

    pub(crate) fn locator_for_root(
        query: &LocatorQuery,
        request: &LocatorResolveRequest,
        root: super::ObservationRoot<'_>,
        deadline: Deadline,
    ) -> Self {
        Self {
            surface: request.surface.unwrap_or_else(|| root.surface()),
            ..Self::locator(query, request, deadline)
        }
    }

    pub(crate) fn selected_hydration(
        query: &LocatorQuery,
        request: &LocatorResolveRequest,
        root: super::ObservationRoot<'_>,
        deadline: Deadline,
    ) -> Self {
        let subtree_query = query.reads_subtrees();
        Self {
            deadline,
            max_raw_depth: if subtree_query {
                request.max_raw_depth
            } else {
                1
            },
            max_logical_depth: if subtree_query {
                request.max_raw_depth
            } else {
                0
            },
            surface: root.surface(),
            evidence_plan: EvidencePlan::rooted(
                EvidenceRequirements::snapshot(),
                EvidenceRequirements::query(query),
            ),
            budget: ObservationBudget::default(),
            observation_mode: ObservationMode {
                text_content: reads_text_content(query),
                ..ObservationMode::default()
            },
        }
    }

    pub fn evidence_for_raw_depth(&self, raw_depth: u8) -> EvidenceRequirements {
        self.evidence_plan.for_raw_depth(raw_depth)
    }

    pub fn descendant_evidence(&self) -> EvidenceRequirements {
        self.evidence_plan.descendants()
    }

    pub fn hydrates_root_name_from_children(&self) -> bool {
        self.evidence_plan.hydrates_root_name_from_children()
    }
}

fn reads_text_content(query: &LocatorQuery) -> bool {
    query.has_text.is_some()
        || [
            query.containment.has.as_deref(),
            query.containment.has_not.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(reads_text_content)
}

#[cfg(test)]
#[path = "observation_text_tests.rs"]
mod tests;
