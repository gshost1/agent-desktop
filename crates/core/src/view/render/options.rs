use crate::NodeId;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Options {
    pub(crate) from: Option<u64>,
    pub(crate) to: Option<u64>,
    pub(crate) rows: Option<(u32, Option<u32>)>,
    pub(crate) root: Option<NodeId>,
    pub(crate) chars: Option<usize>,
    pub(crate) row_limit: usize,
    pub(crate) window: Option<NodeId>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            from: None,
            to: None,
            rows: None,
            root: None,
            chars: Some(3_800),
            row_limit: 12,
            window: None,
        }
    }
}

impl Options {
    pub(super) const PARAGRAPH_LIMIT: usize = 140;

    pub(super) fn prose_limit(self, paragraphs: usize, uncut_width: usize) -> usize {
        if self.chars.is_none() || paragraphs == 0 {
            return Self::PARAGRAPH_LIMIT;
        }
        (Self::PARAGRAPH_LIMIT.saturating_sub(uncut_width) / paragraphs).max(16)
    }
}
