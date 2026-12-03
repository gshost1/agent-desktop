/// How a deferred-row scan chooses rows for full hydration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScanMode {
    /// Prove one locate, action, block target or disappearance.
    #[default]
    Unique,
    /// Enumerate every search hit; no count or rank short-circuit is sound.
    Enumerate,
}
