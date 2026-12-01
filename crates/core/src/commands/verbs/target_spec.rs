use crate::RoleWord;

use super::qualifier::Qualifier;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetSpec {
    Ref(String),
    Name {
        name: String,
        role: Option<RoleWord>,
        qualifier: Option<Qualifier>,
    },
    Menu(Vec<String>),
}
