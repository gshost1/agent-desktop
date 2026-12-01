use crate::engine::model::model_test_support::{SeqIds, app_id, named_node, node};
use crate::engine::model::{ProjectRequest, WindowSource, project};
use crate::{AccessibilityNode, Item, WindowKind};
use std::path::Path;

fn actionable(role: &str, name: &str, token: &str) -> AccessibilityNode {
    let mut item = named_node(role, name);
    item.ref_id = Some(format!("@{token}"));
    item.identity.retained_object = Some(format!("axtok1:{token}"));
    item
}

fn scroll_bar(value: &str, token: &str) -> AccessibilityNode {
    let mut bar = actionable("scrollbar", "", token);
    bar.identity.value = Some(value.to_string());
    bar.presentation.available_actions = vec!["SetValue".to_string()];
    let mut indicator = actionable("handle", "", &format!("{token}-indicator"));
    indicator.identity.value = Some(value.to_string());
    bar.children.push(indicator);
    bar
}

fn signature(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            Item::Control(control) => format!(
                "control {} {:?} {:?}",
                serde_json::to_value(control.role).unwrap(),
                control.name,
                control.value
            ),
            Item::Text(text) => format!("text {:?}", text.text),
            Item::Block(block) => format!("block {:?}", block.label),
        })
        .collect()
}

fn recorded_items_without_scroll_bars() -> (String, Vec<String>) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden-2.0/r1/textedit-document.recording.json");
    let recording: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let items = &recording["calls"][0]["value"]["model"]["windows"][0]["body"]["items"];
    let document = items[0]["value"].as_str().unwrap().to_string();
    let kept = items
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| {
            !item["stable"]["key"]
                .as_str()
                .is_some_and(|key| key.contains("|scrollbar|"))
        })
        .map(|item| match item["type"].as_str().unwrap() {
            "control" => format!(
                "control {} {:?} {:?}",
                item["role"],
                item["name"].as_str().unwrap(),
                item["value"].as_str().map(str::to_string)
            ),
            "text" => format!("text {:?}", item["text"].as_str().unwrap()),
            other => panic!("unexpected item type {other}"),
        })
        .collect();
    (document, kept)
}

#[test]
fn the_textedit_document_projects_without_its_scroll_bars() {
    let (document, expected) = recorded_items_without_scroll_bars();
    assert!(
        expected.len() < 10,
        "the recording carries scroll-bar items to drop"
    );
    let mut text = actionable("textfield", "", "text");
    text.identity.value = Some(document);
    let mut area = node("scrollarea");
    area.children = vec![
        text,
        scroll_bar("0.18518517911434174", "vertical"),
        scroll_bar("0", "horizontal"),
    ];
    let mut window = node("window");
    window.children = vec![
        area,
        actionable("button", "Close", "close"),
        actionable("button", "Full Screen", "full"),
        actionable("button", "Minimize", "min"),
        actionable("menubutton", "document actions", "doc"),
        named_node("statictext", "deskref fixture.txt"),
        named_node("statictext", "deskref fixture.txt"),
    ];
    let projection = project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![WindowSource {
                root: &window,
                key: "w-1".to_string(),
                kind: WindowKind::Window,
                title: "deskref fixture.txt".to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        &mut SeqIds::new(),
    )
    .unwrap();
    let body = &projection.model.windows[0].body.items;
    assert_eq!(signature(body), expected);
    assert!(
        projection
            .refs
            .iter()
            .all(|(_, reference)| !reference.starts_with("@vertical")
                && !reference.starts_with("@horizontal")),
        "{:?}",
        projection.refs
    );
}

fn project_window(children: Vec<AccessibilityNode>) -> crate::engine::model::Projection {
    let mut window = node("window");
    window.children = children;
    project(
        ProjectRequest {
            app: app_id(10),
            version: 1,
            windows: vec![WindowSource {
                root: &window,
                key: "w-1".to_string(),
                kind: WindowKind::Window,
                title: "Doc".to_string(),
                on_screen: true,
            }],
            menubar: None,
            truncated: None,
        },
        &mut SeqIds::new(),
    )
    .unwrap()
}

#[test]
fn a_scrolling_area_keeps_its_block_and_ref_once_its_bars_are_gone() {
    let mut area = actionable("scrollarea", "", "area");
    area.identity.name = None;
    area.presentation.available_actions = vec!["Scroll".to_string()];
    area.children = vec![
        actionable("textfield", "Body", "text"),
        scroll_bar("0.5", "vertical"),
    ];
    let projection = project_window(vec![area]);
    let [Item::Block(block)] = projection.model.windows[0].body.items.as_slice() else {
        panic!("{:?}", projection.model.windows[0].body.items);
    };
    assert!(matches!(&block.items[..], [Item::Control(text)] if text.name == "Body"));
    let mut refs: Vec<_> = projection.refs.iter().map(|(_, r)| r.as_str()).collect();
    refs.sort_unstable();
    assert_eq!(refs, vec!["@area", "@text"]);
    assert!(projection.refs.contains(&(block.id, "@area".to_string())));
}

#[test]
fn a_scroll_bar_without_a_ref_inside_a_control_leaves_its_buttons_out() {
    let mut bar = node("scrollbar");
    bar.children = vec![
        actionable("button", "Line up", "up"),
        actionable("button", "Page down", "down"),
    ];
    let mut edit = actionable("textfield", "Notes", "edit");
    edit.children = vec![bar];
    let projection = project_window(vec![edit]);
    assert!(
        matches!(
            projection.model.windows[0].body.items.as_slice(),
            [Item::Control(control)] if control.name == "Notes"
        ),
        "{:?}",
        projection.model.windows[0].body.items
    );
}
