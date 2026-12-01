use super::verb::Verb;

#[derive(Debug)]
pub struct Step {
    pub line: usize,
    pub app: Option<String>,
    pub verb: Verb,
}
