use serde::{Deserialize, Serialize};

/// The fixed role vocabulary the view prints; the engine maps every platform role to one of these words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RoleWord {
    Button,
    Link,
    Textbox,
    Checkbox,
    Switch,
    Radio,
    Select,
    Slider,
    Stepper,
    Tab,
    Row,
    Cell,
    Menuitem,
    Disclosure,
    Item,
}
