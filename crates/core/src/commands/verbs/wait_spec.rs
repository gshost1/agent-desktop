use super::target_spec::TargetSpec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitSpec {
    Text(String),
    Gone(String),
    Window(String),
    State { target: TargetSpec, state: String },
}
