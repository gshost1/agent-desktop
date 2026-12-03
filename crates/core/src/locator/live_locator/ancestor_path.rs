/// Whether an element already occurs on the current ancestor path. The check
/// is deliberately path-local rather than global: the same element may appear
/// under a sibling later, while a descendant pointing back to an ancestor is
/// cyclic evidence and must fail closed.
pub fn ancestor_path_contains(ancestors: impl IntoIterator<Item = usize>, element: usize) -> bool {
    ancestors.into_iter().any(|ancestor| ancestor == element)
}

#[cfg(test)]
#[path = "ancestor_path_tests.rs"]
mod tests;
