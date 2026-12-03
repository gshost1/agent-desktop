use crate::Role;
use crate::refs::ref_alloc::is_ref_able_role_actions;

/// The model-node kind a scanned accessibility node can produce for locator resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanCandidate {
    Control,
    PotentialControl,
    Text,
    Other,
}

impl ScanCandidate {
    /// The candidate a platform role may project to when the scan has no
    /// action evidence. Interactive roles are definite controls; other
    /// containers stay candidates so a matching one can be hydrated and have
    /// its actions resolved fully.
    pub fn for_role(role: &str) -> Self {
        let role = Role::from_token(role);
        if role.is_interactive() {
            return Self::Control;
        }
        if text_role(role) {
            return Self::Text;
        }
        Self::PotentialControl
    }

    /// The candidate once action evidence is known, using the same rule ref
    /// projection uses: interactive role or a primary advertised action.
    pub fn for_role_actions(role: &str, available_actions: &[String]) -> Self {
        let role = Role::from_token(role);
        if is_ref_able_role_actions(role.as_str(), available_actions) {
            return Self::Control;
        }
        if text_role(role) {
            return Self::Text;
        }
        Self::Other
    }

    /// Whether a scan-time candidate is definite enough to prove a count-based
    /// ambiguity before hydration. Potential containers must hydrate first.
    pub fn count_evidence_complete(self) -> bool {
        !matches!(self, Self::PotentialControl)
    }
}

/// The candidacy rule locator resolution applies: controls can answer every
/// locate target, while text items answer only a pure text target.
pub fn admits_candidate(
    name: Option<&str>,
    role: Option<&str>,
    text: Option<&str>,
    candidate: ScanCandidate,
) -> bool {
    match candidate {
        ScanCandidate::Control | ScanCandidate::PotentialControl => true,
        ScanCandidate::Text => name.is_none() && role.is_none() && text.is_some(),
        ScanCandidate::Other => false,
    }
}

fn text_role(role: Role) -> bool {
    matches!(
        role,
        Role::StaticText
            | Role::Heading
            | Role::Paragraph
            | Role::Status
            | Role::Document
            | Role::Article
    )
}

/// Whether column children duplicate rows rather than carrying independent content.
pub fn column_children_duplicate(parent_role: Option<&str>) -> bool {
    matches!(parent_role, Some("table" | "outline"))
}

#[cfg(test)]
#[path = "scan_candidate_tests.rs"]
mod tests;
