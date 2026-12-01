//! The platform-free half of the engine: the elided app model, its diff, node identity and the
//! engine implementations that sit on `PlatformAdapter` (spec/engine-contract-2.0.md §2-§7).

pub(crate) mod id_assigner;
pub(crate) mod identity;
pub(crate) mod legacy;
pub(crate) mod model;
pub(crate) mod node_key;
pub(crate) mod settle;
pub(crate) mod stub_engine;
