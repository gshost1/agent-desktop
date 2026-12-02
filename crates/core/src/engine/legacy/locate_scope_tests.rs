use super::anchor;
use crate::{AppId, AppModel, Block, BlockKind, Item, NodeId, TextItem, WindowKind, WindowModel};

fn block(id: u64, label: Option<&str>, items: Vec<Item>) -> Block {
    Block {
        id: NodeId(id),
        kind: BlockKind::Group,
        label: label.map(str::to_owned),
        items,
        rows_below: None,
    }
}

fn text(id: u64, text: &str) -> Item {
    Item::Text(TextItem {
        id: NodeId(id),
        text: text.into(),
    })
}

fn model(body: Block) -> AppModel {
    AppModel {
        app: AppId {
            pid: 1,
            bundle_id: None,
            name: "fixture".into(),
            started_ms: 1,
        },
        version: 0,
        windows: vec![WindowModel {
            id: body.id,
            kind: WindowKind::Window,
            title: "fixture".into(),
            on_screen: true,
            body,
        }],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

#[test]
fn a_block_and_its_direct_label_text_are_one_anchor() {
    let labelled = block(20, Some("Details"), vec![text(30, "Details")]);
    let model = model(block(10, None, vec![Item::Block(labelled)]));

    assert_eq!(anchor(&model, "details").unwrap(), NodeId(20));
}

#[test]
fn repeated_text_outside_the_blocks_own_label_stays_ambiguous() {
    let labelled = block(20, Some("Details"), vec![text(30, "Details")]);
    let other = block(40, None, vec![text(50, "Details")]);
    let model = model(block(
        10,
        None,
        vec![Item::Block(labelled), Item::Block(other)],
    ));

    let error = anchor(&model, "details").unwrap_err();

    assert_eq!(error.code, crate::RefusalCode::LocateAmbiguous);
    assert_eq!(error.candidates, vec![NodeId(20), NodeId(50)]);
}
