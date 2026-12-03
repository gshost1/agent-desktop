use std::fs;
use std::path::Path;

use super::shared_tests::{app, model};
use super::{DiskSessionState, MAX_COMMIT_BYTES};
use crate::refs::book::session_state::SessionState;
use crate::refs::refs_test_support::TempDir;
use crate::{AppModel, Block, BlockKind, Deadline, NodeId, WindowKind, WindowModel};

fn open(root: &Path, session: &str) -> DiskSessionState {
    DiskSessionState::open(root, session, Deadline::standard().unwrap()).unwrap()
}

fn large_model(app: &crate::AppId, version: u64, title_bytes: usize) -> AppModel {
    let mut model = model(app, version);
    model.windows.push(WindowModel {
        id: NodeId(1),
        kind: WindowKind::Window,
        title: "x".repeat(title_bytes),
        on_screen: true,
        body: Block {
            id: NodeId(2),
            kind: BlockKind::Group,
            label: None,
            items: vec![],
            rows_below: None,
        },
    });
    model
}

#[test]
fn disk_session_record_view_preserves_model_across_reopen() {
    let root = TempDir::new();
    let app = app(1);
    let viewed = model(&app, 7);
    let mut state = open(&root, "caller");
    state.record_view(&viewed);
    state.commit().unwrap();
    drop(state);

    let reopened = open(&root, "caller");
    assert_eq!(reopened.cursor(&app), Some(7));
    assert_eq!(reopened.model(&app, 7), Some(viewed.clone()));
    assert_eq!(reopened.latest_model(&app), Some(viewed));
}

#[test]
fn oversized_model_cache_is_evicted_before_commit_and_reopens() {
    let root = TempDir::new();
    let apps: Vec<_> = (1..=6).map(app).collect();
    let mut state = open(&root, "caller");
    for (index, app) in apps.iter().enumerate() {
        state.record_view(&large_model(app, index as u64 + 1, 3 * 1024 * 1024));
    }
    state.commit().unwrap();
    let written = fs::read(root.join("sessions").join("caller").join("state.json")).unwrap();
    assert!(written.len() <= MAX_COMMIT_BYTES);
    drop(state);

    let reopened = open(&root, "caller");
    for (index, app) in apps.iter().enumerate() {
        assert_eq!(reopened.cursor(app), Some(index as u64 + 1));
    }
    for (index, app) in apps.iter().enumerate().take(4) {
        assert_eq!(reopened.model(app, index as u64 + 1), None);
        assert_eq!(reopened.latest_model(app), None);
    }
    for (index, app) in apps.iter().enumerate().skip(4) {
        assert!(reopened.model(app, index as u64 + 1).is_some());
        assert!(reopened.latest_model(app).is_some());
    }
}
