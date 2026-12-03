use crate::{
    AppId, AppModel, Block, BlockKind, Change, ChangeSet, ChangesSince, Control, ControlState,
    Item, MemorySessionState, NodeId, Observation, RoleWord, SessionState, StableKey, WindowKind,
    WindowModel,
};

use super::{ActionContext, ChangeContext, PipelineInput, TailMode, render_tail};

fn app() -> AppId {
    AppId {
        pid: 1,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1,
    }
}

fn model(app: &AppId, version: u64, title: &str) -> AppModel {
    AppModel {
        app: app.clone(),
        version,
        windows: vec![WindowModel {
            id: NodeId(10),
            kind: WindowKind::Window,
            title: title.into(),
            on_screen: true,
            body: Block {
                id: NodeId(11),
                kind: BlockKind::Group,
                label: None,
                items: vec![Item::Control(Control {
                    id: NodeId(20),
                    stable: StableKey {
                        key: "save".into(),
                        ambiguous: false,
                    },
                    name: "Save".into(),
                    role: RoleWord::Button,
                    value: None,
                    state: ControlState {
                        states: vec![],
                        options: None,
                        actions: vec![],
                        visible: true,
                    },
                    rebound: false,
                })],
                rows_below: None,
            },
        }],
        menubar: None,
        focused: None,
        truncated: None,
    }
}

#[test]
fn a_full_view_fallback_prints_and_records_the_freshest_observation() {
    let app = app();
    let before = model(&app, 5, "Before");
    let observed = model(&app, 7, "Observed");
    let changes = ChangeSet {
        from: 5,
        to: 6,
        records: vec![Change::Title {
            window: NodeId(10),
            old: "Before".into(),
            new: "Outcome".into(),
        }],
        churn: vec![],
        overflow: true,
    };
    let empty = ChangeSet {
        from: 5,
        to: 7,
        records: vec![],
        churn: vec![],
        overflow: false,
    };
    let mut session = MemorySessionState::new();
    session.record_view(&before);
    let output = render_tail(
        &mut session,
        PipelineInput {
            app: &app,
            mode: TailMode::Delta {
                empty_line: Some("no visible page change\n"),
                allow_first_look: false,
            },
            observation: Ok(Observation {
                model: observed,
                changes: Some(ChangesSince::Changes(empty)),
            }),
            changes: ChangeContext {
                live_before: None,
                fallback_changes: None,
                authoritative_changes: Some(&changes),
            },
            action: ActionContext {
                target: None,
                delivered: false,
            },
            options: Default::default(),
            notes: &[],
        },
    );
    assert!(
        output.effects.contains("too many changes: full view"),
        "{}",
        output.effects
    );
    assert!(
        output.effects.contains("window \"Observed\""),
        "{}",
        output.effects
    );
    assert!(
        !output.effects.contains("window \"Outcome\""),
        "{}",
        output.effects
    );
    assert_eq!(session.cursor(&app), Some(7));
    assert_eq!(
        session
            .latest_model(&app)
            .map(|model| model.windows[0].title.clone()),
        Some("Observed".into())
    );
}
