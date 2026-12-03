use super::{ScanMode, ScanQuery};
use crate::{Anchor, EngineLocator, RoleWord, Target};
use std::sync::Arc;

/// Platform-neutral evidence a deferred-row scan must gather for one locate,
/// block, search or disappearance query. The scan is an optimisation of the
/// same resolution proof: it may skip work only when the answer is already
/// certain, and otherwise reads every row it was asked to scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredRowScan {
    pub(crate) query: ScanQuery,
    pub(crate) mode: ScanMode,
    pub(crate) nth: Option<u32>,
    pub(crate) within_token: Option<Vec<u8>>,
    pub(crate) scoped: bool,
}

impl DeferredRowScan {
    pub fn for_target(target: &Target) -> Option<Arc<Self>> {
        match target {
            Target::Locate { locator } => Self::for_locator(locator),
            Target::Block { label } => Some(Arc::new(Self {
                query: ScanQuery {
                    block_label: Some(label.clone()),
                    ..ScanQuery::default()
                },
                mode: ScanMode::Unique,
                nth: None,
                within_token: None,
                scoped: false,
            })),
            Target::Id { .. } => None,
        }
    }

    pub fn for_locator(locator: &EngineLocator) -> Option<Arc<Self>> {
        Self::for_locator_mode(locator, ScanMode::Unique, None)
    }

    pub fn for_locator_mode(
        locator: &EngineLocator,
        mode: ScanMode,
        within_token: Option<Vec<u8>>,
    ) -> Option<Arc<Self>> {
        let EngineLocator::Match {
            name,
            role,
            text,
            within,
            nth,
            after,
        } = locator
        else {
            return None;
        };
        let scope_texts = [within, after]
            .into_iter()
            .flatten()
            .filter_map(|anchor| match anchor {
                Anchor::Text { text } => Some(text.clone()),
                Anchor::Id { .. } => None,
            })
            .collect();
        Some(Arc::new(Self {
            query: ScanQuery {
                role: role.clone(),
                name: name.clone(),
                text: text.clone(),
                block_label: None,
                scope_texts,
            },
            mode,
            nth: nth.or(after.as_ref().map(|_| 1)),
            within_token,
            scoped: within.is_some() || after.is_some(),
        }))
    }

    pub fn for_search(text: &str, role: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            query: ScanQuery {
                role: role.map(str::to_owned),
                text: Some(text.to_owned()),
                ..ScanQuery::default()
            },
            mode: ScanMode::Enumerate,
            nth: None,
            within_token: None,
            scoped: false,
        })
    }

    pub fn with_within_token(mut self, token: Option<Vec<u8>>) -> Self {
        self.within_token = token;
        self
    }

    pub fn mode(&self) -> ScanMode {
        self.mode
    }

    pub fn query(&self) -> &ScanQuery {
        &self.query
    }

    pub fn nth(&self) -> Option<u32> {
        self.nth
    }

    pub fn needs_value(&self) -> bool {
        self.query.needs_value() || self.mode == ScanMode::Enumerate
    }

    pub fn reads_text(&self) -> bool {
        self.query.text.is_some()
    }

    pub fn reads_pure_text(&self) -> bool {
        self.query.pure_text()
    }

    pub fn is_block_scan(&self) -> bool {
        self.query.block_label.is_some()
    }

    pub fn is_search(&self) -> bool {
        self.mode == ScanMode::Enumerate
    }

    pub fn scoped(&self) -> bool {
        self.scoped || self.within_token.is_some() || !self.query.scope_texts.is_empty()
    }

    pub fn rows_impossible(&self) -> bool {
        self.query.role.as_deref().is_some_and(|role| {
            role.eq_ignore_ascii_case("menuitem") || role.eq_ignore_ascii_case("menu_item")
        })
    }

    /// Sound early exits available before a deferred list is scanned. Matches
    /// are `(document path, rank, definite)` triples already proven in chrome.
    pub fn skips_list(&self, list_path: &[usize], chrome: &[(Vec<usize>, usize, bool)]) -> bool {
        if self.rows_impossible() {
            return true;
        }
        if self.scoped() {
            return false;
        }
        let tier_zero = chrome
            .iter()
            .filter(|(_, rank, definite)| *rank == 0 && *definite)
            .map(|(path, _, _)| path)
            .collect::<Vec<_>>();
        if self.nth.is_none() && tier_zero.len() >= 2 {
            return true;
        }
        if let Some(nth) = self.nth {
            let needed = usize::try_from(nth).unwrap_or(usize::MAX);
            return needed > 0
                && tier_zero.len() >= needed
                && tier_zero[..needed]
                    .iter()
                    .all(|path| path.as_slice() < list_path);
        }
        false
    }

    pub fn skipped_list_outcome(
        &self,
        list_path: &[usize],
        chrome: &[(Vec<usize>, usize, bool)],
    ) -> Option<super::DeferredScanOutcome> {
        self.skips_list(list_path, chrome)
            .then_some(super::DeferredScanOutcome::Complete)
    }

    pub fn matches_needed(&self) -> usize {
        self.nth
            .and_then(|nth| usize::try_from(nth).ok())
            .unwrap_or(2)
            .max(1)
    }

    /// Whether this platform role can produce the contract role the query asks for.
    pub fn role_matches(&self, platform_role: &str) -> bool {
        self.query.role.as_deref().is_none_or(|expected| {
            RoleWord::from_platform_role(platform_role)
                .as_str()
                .eq_ignore_ascii_case(expected)
        })
    }
}

#[cfg(test)]
#[path = "deferred_row_scan_tests.rs"]
mod tests;
