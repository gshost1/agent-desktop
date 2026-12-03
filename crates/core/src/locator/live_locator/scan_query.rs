/// The platform-neutral locator evidence a deferred-row scan must test.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanQuery {
    pub(crate) role: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) text: Option<String>,
    pub(crate) block_label: Option<String>,
    pub(crate) scope_texts: Vec<String>,
}

impl ScanQuery {
    pub(crate) fn needs_value(&self) -> bool {
        self.text.is_some() || !self.scope_texts.is_empty()
    }

    pub(crate) fn pure_text(&self) -> bool {
        self.text.is_some()
            && self.name.is_none()
            && self.role.is_none()
            && self.block_label.is_none()
    }
}
