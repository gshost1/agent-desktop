/// The result of trying to make one menu level readable. `input_sent` records whether opening it sent input,
/// because every failure after that input is delivery-uncertain rather than a pre-delivery refusal.
#[derive(Debug)]
pub(crate) struct OpenOutcome {
    pub(crate) readable: bool,
    pub(crate) input_sent: bool,
}
