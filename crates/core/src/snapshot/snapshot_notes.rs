/// What a snapshot reports beside its tree: why its tokenless refs are
/// unproven, if they are, which channel read it, if the surface names one, and
/// whether the refmap size cap cut the tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapshotNotes {
    /// Set when the whole-window read that proves tokenless refs failed or was
    /// cut short; it says why, and those refs are refused when used.
    pub identity_unproven: Option<String>,
    pub channel: Option<crate::SnapshotChannel>,
    /// Set when the refs the tree needed did not fit the stored refmap cap, so
    /// the tree was cut after the last ref that fit.
    pub refmap_capped: bool,
    /// A locator scan of deferred rows finished with complete role, name and
    /// child evidence, even though those rows were not fully hydrated.
    pub locator_scan_complete: bool,
}
