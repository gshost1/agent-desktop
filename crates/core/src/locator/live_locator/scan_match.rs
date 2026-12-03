/// One scanned node that may participate in locator resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanMatch {
    pub path: Vec<usize>,
    pub rank: usize,
    pub definite: bool,
}
