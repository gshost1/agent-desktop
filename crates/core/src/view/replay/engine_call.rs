use serde::{Deserialize, Serialize};

use crate::contract::app_id::AppId;
use crate::contract::engine_action::EngineAction;
use crate::contract::engine_locator::EngineLocator;
use crate::contract::node_id::NodeId;
use crate::contract::target::Target;
use crate::contract::wait_condition::WaitCondition;

/// One `Engine` method call with its arguments, minus the deadline, as recorded and matched on replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum EngineCall {
    Apps,
    Windows {
        app: AppId,
    },
    Model {
        app: AppId,
        window: Option<NodeId>,
    },
    Observe {
        app: AppId,
        window: Option<NodeId>,
        since: Option<u64>,
    },
    ChangesSince {
        app: AppId,
        version: u64,
    },
    Locate {
        app: AppId,
        locator: EngineLocator,
    },
    Act {
        app: AppId,
        target: Target,
        action: EngineAction,
    },
    Search {
        app: AppId,
        text: String,
        role: Option<String>,
    },
    Read {
        app: AppId,
        scope: Option<NodeId>,
    },
    Screenshot {
        app: AppId,
        node: Option<NodeId>,
    },
    Launch {
        name: String,
    },
    Quit {
        app: AppId,
    },
    Focus {
        app: AppId,
        window: NodeId,
    },
    Wait {
        app: AppId,
        condition: WaitCondition,
    },
}

impl EngineCall {
    pub fn method(&self) -> &'static str {
        match self {
            Self::Apps => "apps",
            Self::Windows { .. } => "windows",
            Self::Model { .. } => "model",
            Self::Observe { .. } => "observe",
            Self::ChangesSince { .. } => "changes_since",
            Self::Locate { .. } => "locate",
            Self::Act { .. } => "act",
            Self::Search { .. } => "search",
            Self::Read { .. } => "read",
            Self::Screenshot { .. } => "screenshot",
            Self::Launch { .. } => "launch",
            Self::Quit { .. } => "quit",
            Self::Focus { .. } => "focus",
            Self::Wait { .. } => "wait",
        }
    }
}
