use crate::RoleWord;

/// The contract role word for a canonical platform role; no platform role name crosses the seam.
pub(crate) fn role_word(role: &str) -> RoleWord {
    RoleWord::from_platform_role(role)
}

/// The word as the view prints it, which is also the role part of a stable key.
pub(crate) fn role_word_text(word: RoleWord) -> &'static str {
    word.as_str()
}

#[cfg(test)]
#[path = "role_word_tests.rs"]
mod tests;
