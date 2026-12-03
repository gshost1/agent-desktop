use crate::Role;

/// The model-node kind a scanned accessibility node can produce for locator resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanCandidate {
    Control,
    Text,
    Other,
}

impl ScanCandidate {
    /// The candidate a platform role may project to during a deferred scan.
    /// Interactive roles, plus rows and disclosures whose actionability is a
    /// platform capability, can be controls. Read-only text leaves can be
    /// text items. Containers are neither target kind themselves.
    pub fn for_role(role: &str) -> Self {
        let role = Role::from_token(role);
        if role.is_interactive() || matches!(role, Role::Row | Role::Disclosure) {
            return Self::Control;
        }
        if matches!(
            role,
            Role::StaticText
                | Role::Heading
                | Role::Paragraph
                | Role::Status
                | Role::Document
                | Role::Article
        ) {
            return Self::Text;
        }
        Self::Other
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
        ScanCandidate::Control => true,
        ScanCandidate::Text => name.is_none() && role.is_none() && text.is_some(),
        ScanCandidate::Other => false,
    }
}

/// Whether column children duplicate rows rather than carrying independent content.
pub fn column_children_duplicate(parent_role: Option<&str>) -> bool {
    matches!(parent_role, Some("table" | "outline"))
}

#[cfg(test)]
#[path = "scan_candidate_tests.rs"]
mod tests;
