use crate::{NodeId, RefEntry};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(crate) struct RefBinding {
    pub(crate) id: NodeId,
    pub(crate) entry: RefEntry,
}
