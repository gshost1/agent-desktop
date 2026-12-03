/// The target a segment walk reached and whether opening any ancestor menu sent input.
#[derive(Debug)]
pub(crate) struct SegmentWalkOutcome<T> {
    pub(crate) target: T,
    pub(crate) input_sent: bool,
}
