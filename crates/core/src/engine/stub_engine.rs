use crate::Engine;

/// The engine on a platform without one: every call is `platform_not_supported`. It keeps `src/`
/// building and the surface's replay tests running on Linux.
#[derive(Debug, Default, Clone, Copy)]
pub struct StubEngine;

impl Engine for StubEngine {}

#[cfg(test)]
#[path = "stub_engine_tests.rs"]
mod tests;
