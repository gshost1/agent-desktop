use crate::{
    AccessibilityNode, AdapterError, AppId, AppModel, Block, BlockKind, Control, ControlState,
    IdAssigner, Item, NodeId, NodeIdentity, NodeKey, NodePresentation, RoleWord, StableKey,
    TextItem, WindowKind, WindowModel,
};
use std::collections::HashMap;

pub(crate) struct SeqIds {
    next: u64,
    by_key: HashMap<NodeKey, NodeId>,
    by_id: HashMap<NodeId, NodeKey>,
}

impl SeqIds {
    pub(crate) fn new() -> Self {
        Self {
            next: 1,
            by_key: HashMap::new(),
            by_id: HashMap::new(),
        }
    }

    pub(crate) fn key_for(&self, id: NodeId) -> Option<&NodeKey> {
        self.by_id.get(&id)
    }
}

impl IdAssigner for SeqIds {
    fn assign(&mut self, key: &NodeKey) -> Result<NodeId, AdapterError> {
        if let Some(&id) = self.by_key.get(key) {
            return Ok(id);
        }
        let id = NodeId(self.next);
        self.next += 1;
        self.by_key.insert(key.clone(), id);
        self.by_id.insert(id, key.clone());
        Ok(id)
    }
}

pub(crate) fn node(role: &str) -> AccessibilityNode {
    AccessibilityNode {
        ref_id: None,
        role: role.to_string(),
        identity: NodeIdentity::default(),
        presentation: NodePresentation::default(),
        children_count: None,
        subtree_truncated: false,
        children: Vec::new(),
    }
}

pub(crate) fn named_node(role: &str, name: &str) -> AccessibilityNode {
    let mut item = node(role);
    item.identity.name = Some(name.to_string());
    item
}

pub(crate) fn app_id(pid: i32) -> AppId {
    AppId {
        pid,
        bundle_id: Some("com.example.test".to_string()),
        name: "TestApp".to_string(),
        started_ms: 0,
    }
}

pub(crate) fn control_item(id: u64, role: RoleWord, name: &str) -> Item {
    Item::Control(Control {
        id: NodeId(id),
        stable: StableKey {
            key: format!("k:{id}:{name}"),
            ambiguous: false,
        },
        role,
        name: name.to_string(),
        value: None,
        state: ControlState {
            states: Vec::new(),
            options: None,
            actions: Vec::new(),
            visible: true,
        },
        rebound: false,
    })
}

pub(crate) fn text_item(id: u64, text: &str) -> Item {
    Item::Text(TextItem {
        id: NodeId(id),
        text: text.to_string(),
    })
}

pub(crate) fn block_item(id: u64, kind: BlockKind, label: Option<&str>, items: Vec<Item>) -> Item {
    Item::Block(Block {
        id: NodeId(id),
        kind,
        label: label.map(str::to_string),
        items,
        rows_below: None,
    })
}

pub(crate) fn window_model(id: u64, title: &str, items: Vec<Item>) -> WindowModel {
    WindowModel {
        id: NodeId(id),
        kind: WindowKind::Window,
        title: title.to_string(),
        on_screen: true,
        body: Block {
            id: NodeId(id),
            kind: BlockKind::Group,
            label: None,
            items,
            rows_below: None,
        },
    }
}

pub(crate) fn app_model(version: u64, windows: Vec<WindowModel>) -> AppModel {
    AppModel {
        app: app_id(42),
        version,
        windows,
        menubar: None,
        focused: None,
        truncated: None,
    }
}

pub(crate) struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub(crate) fn range(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        (self.next_u64() as usize) % upper
    }

    pub(crate) fn coin(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}
