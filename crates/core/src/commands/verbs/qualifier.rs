#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Qualifier {
    Nth(u32),
    In(String),
    After(String),
}
