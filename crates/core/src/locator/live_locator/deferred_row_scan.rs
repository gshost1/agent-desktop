use super::deferred_scan_outcome::DeferredScanOutcome;
use super::scan_candidate::{ScanCandidate, admits_candidate};
use crate::{Anchor, EngineLocator, RoleWord, Target};
use std::sync::Arc;

/// Platform-neutral evidence a deferred-row scan must gather for one locate or
/// block target. The scan is an optimisation of the same uniqueness proof: it
/// may skip work only when the answer is already certain, and otherwise reads
/// every row it was asked to scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredRowScan {
    pub(crate) role: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) block_label: Option<String>,
    pub(crate) scope_texts: Vec<String>,
    pub(crate) scoped: bool,
    pub(crate) nth: Option<u32>,
}

impl DeferredRowScan {
    pub fn for_target(target: &Target) -> Option<Arc<Self>> {
        match target {
            Target::Locate { locator } => Self::for_locator(locator),
            Target::Block { label } => Some(Arc::new(Self {
                role: None,
                name: None,
                text: None,
                block_label: Some(label.clone()),
                scope_texts: Vec::new(),
                scoped: false,
                nth: None,
            })),
            Target::Id { .. } => None,
        }
    }

    pub fn for_locator(locator: &EngineLocator) -> Option<Arc<Self>> {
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
            role: role.clone(),
            name: name.clone(),
            text: text.clone(),
            block_label: None,
            scope_texts,
            scoped: within.is_some() || after.is_some(),
            nth: nth.or(after.as_ref().map(|_| 1)),
        }))
    }

    /// Whether the scan never needs rows for this target because the role's
    /// platform vocabulary places it outside deferred tables and lists.
    pub fn nth(&self) -> Option<u32> {
        self.nth
    }

    pub fn reads_text(&self) -> bool {
        self.text.is_some()
    }

    pub fn reads_pure_text(&self) -> bool {
        self.text.is_some()
            && self.name.is_none()
            && self.role.is_none()
            && self.block_label.is_none()
    }

    pub fn is_block_scan(&self) -> bool {
        self.block_label.is_some()
    }

    pub fn rows_impossible(&self) -> bool {
        self.role.as_deref().is_some_and(|role| {
            role.eq_ignore_ascii_case("menuitem") || role.eq_ignore_ascii_case("menu_item")
        })
    }

    /// Sound early exits available before a deferred list is scanned. Tier-0
    /// paths are exact normalized target names already proven in the chrome,
    /// in document order. Without `nth`, two are an ambiguity proof. With
    /// `nth`, matches after the selected document position cannot change it.
    pub fn skips_list(&self, list_path: &[usize], chrome_tier0: &[Vec<usize>]) -> bool {
        if self.rows_impossible() {
            return true;
        }
        if self.scoped {
            return false;
        }
        if self.nth.is_none() && chrome_tier0.len() >= 2 {
            return true;
        }
        if let Some(nth) = self.nth {
            let needed = usize::try_from(nth).unwrap_or(usize::MAX);
            return needed > 0
                && chrome_tier0.len() >= needed
                && chrome_tier0[..needed]
                    .iter()
                    .all(|path| path_order(path, list_path).is_lt());
        }
        false
    }

    /// The evidence recorded for a list the scan soundly skips. The rows stay
    /// unread for view and diff purposes, but locator completeness is proven
    /// by the same ordering or role reasoning that made the skip sound.
    pub fn skipped_list_outcome(
        &self,
        list_path: &[usize],
        chrome_tier0: &[Vec<usize>],
    ) -> Option<DeferredScanOutcome> {
        self.skips_list(list_path, chrome_tier0)
            .then_some(DeferredScanOutcome::Complete)
    }

    /// The best locator rank this node's resolved accessible evidence gives
    /// the target, using the same normalization and ranking as engine locate.
    pub fn matches_target(
        &self,
        role: &str,
        name: Option<&str>,
        description: Option<&str>,
        value: Option<&str>,
    ) -> Option<usize> {
        if let Some(expected) = &self.role {
            let actual = RoleWord::from_platform_role(role).as_str();
            if !actual.eq_ignore_ascii_case(expected) {
                return None;
            }
        }
        if let Some(label) = &self.block_label {
            return (name.is_some_and(|name| normalize(name) == normalize(label))).then_some(0);
        }
        if let Some(text) = &self.text
            && scope_rank(name.unwrap_or_default(), value, &normalize(text)).is_none()
        {
            return None;
        }
        match &self.name {
            Some(query) => rank(name.unwrap_or_default(), description, &normalize(query)),
            None => Some(0),
        }
    }

    pub fn is_tier_zero(
        &self,
        role: &str,
        name: Option<&str>,
        description: Option<&str>,
        value: Option<&str>,
    ) -> bool {
        self.matches_target(role, name, description, value) == Some(0)
    }

    /// Whether resolution may consider this candidate kind for the target.
    pub fn admits(&self, candidate: ScanCandidate) -> bool {
        admits_candidate(
            self.name.as_deref(),
            self.role.as_deref(),
            self.text.as_deref(),
            candidate,
        )
    }

    /// Whether containment is part of the target. Until the scan proves the
    /// scoped subtree's platform path, count-based short-circuiting is unsafe.
    pub fn scoped(&self) -> bool {
        self.scoped
    }

    /// Match evidence only when this candidate kind is one resolution uses.
    pub fn matches_candidate(
        &self,
        candidate: ScanCandidate,
        role: &str,
        name: Option<&str>,
        description: Option<&str>,
        value: Option<&str>,
    ) -> Option<usize> {
        (self.is_block_scan() || self.admits(candidate))
            .then(|| self.matches_target(role, name, description, value))
            .flatten()
    }

    pub fn matches_scope(&self, name: Option<&str>, value: Option<&str>) -> bool {
        !self.scope_texts.is_empty()
            && self
                .scope_texts
                .iter()
                .any(|text| scope_rank(name.unwrap_or_default(), value, &normalize(text)).is_some())
    }

    /// How many target matches a scan must retain for the model resolver to
    /// reach the same verdict. A plain target needs two to prove ambiguity;
    /// `nth` needs only the selected document position.
    pub fn matches_needed(&self) -> usize {
        self.nth
            .and_then(|nth| usize::try_from(nth).ok())
            .unwrap_or(2)
            .max(1)
    }

    /// How many scan matches may be retained before hydration decisions.
    /// Scoped locators keep every match because containment has not yet been
    /// proven, so an out-of-scope prefix cannot hide the scoped match.
    pub fn match_cap(&self) -> usize {
        if self.scoped {
            usize::MAX
        } else {
            self.matches_needed().max(2)
        }
    }

    /// The retained matches after the best rank is known. Capping before this
    /// choice can hide an exact match behind earlier weak ones, so the cap is
    /// applied only inside the winning rank.
    pub fn decisive_match_indices(&self, ranks: &[usize]) -> Vec<usize> {
        if self.scoped {
            return (0..ranks.len()).collect();
        }
        let Some(best) = ranks.iter().copied().min() else {
            return Vec::new();
        };
        ranks
            .iter()
            .enumerate()
            .filter(|(_, rank)| **rank == best)
            .take(self.match_cap())
            .map(|(index, _)| index)
            .collect()
    }
}

/// Whether a deferred scan may read a value for locator evidence. Value reads
/// wait for positive, complete role and subrole evidence; uncertainty fails the
/// node closed instead of risking a secure-field read.
pub fn scan_value_permitted(
    role: Option<&str>,
    subrole: Option<&str>,
    subrole_answered: bool,
    wanted: bool,
) -> bool {
    wanted
        && subrole_answered
        && role.is_some_and(|role| role != "AXSecureTextField")
        && subrole != Some("AXSecureTextField")
}

/// Joins the child-derived labels a scan retained and fails the label closed
/// when label-bearing content outside the scan's hydration-compatible window
/// means the joined value is not fully known.
pub fn scan_child_label_result(
    labels: Vec<String>,
    overflow_has_label: bool,
) -> (Option<String>, bool) {
    let mut unique = Vec::new();
    for label in labels {
        if !label.trim().is_empty() && !unique.iter().any(|existing| existing == &label) {
            unique.push(label);
        }
    }
    (
        (!unique.is_empty()).then(|| unique.join(" ")),
        !overflow_has_label,
    )
}

pub fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .trim_end_matches([':', '*'])
        .trim_end()
        .to_owned()
}

pub fn rank(name: &str, description: Option<&str>, query: &str) -> Option<usize> {
    if query.is_empty() {
        return None;
    }
    let name = normalize(name);
    let description = description.map(normalize).unwrap_or_default();
    if name == query {
        Some(0)
    } else if description == query {
        Some(1)
    } else if name.starts_with(query) && boundary_after(&name, query.len()) {
        Some(2)
    } else if contains_words(&name, query) {
        Some(3)
    } else if contains_words(&description, query) {
        Some(4)
    } else {
        None
    }
}

pub fn scope_rank(name: &str, value: Option<&str>, query: &str) -> Option<u8> {
    if query.is_empty() {
        return None;
    }
    [Some(name), value]
        .into_iter()
        .flatten()
        .map(normalize)
        .filter_map(|text| {
            if text == query {
                Some(1)
            } else if contains_words(&text, query) {
                Some(2)
            } else if text.contains(query) {
                Some(3)
            } else {
                None
            }
        })
        .min()
}

fn contains_words(haystack: &str, query: &str) -> bool {
    haystack.match_indices(query).any(|(start, _)| {
        let before = haystack[..start].chars().next_back();
        before.is_none_or(|c| !c.is_alphanumeric()) && boundary_after(haystack, start + query.len())
    })
}

fn boundary_after(haystack: &str, end: usize) -> bool {
    haystack[end..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_alphanumeric())
}

fn path_order(left: &[usize], right: &[usize]) -> std::cmp::Ordering {
    left.cmp(right)
}

#[cfg(test)]
#[path = "deferred_row_scan_tests.rs"]
mod tests;
