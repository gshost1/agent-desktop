use agent_desktop_core::{
    AppId, AppModel, EngineCall, EngineError, MemorySessionState, NodeId, RecordedCall,
    RecordedResult, Recording, RefNumber, RefOwner, RefusalCode, ReplayEngine, SessionError,
    SessionState,
};
use serde_json::json;

use super::*;

#[derive(Default)]
struct RecordingSession {
    state: MemorySessionState,
    commits: usize,
    fail_commit: bool,
}

impl SessionState for RecordingSession {
    fn next_number(&self) -> RefNumber {
        self.state.next_number()
    }

    fn number(&mut self, owner: &RefOwner) -> RefNumber {
        self.state.number(owner)
    }

    fn existing(&self, owner: &RefOwner) -> Option<RefNumber> {
        self.state.existing(owner)
    }

    fn owner(&self, number: RefNumber) -> Option<RefOwner> {
        self.state.owner(number)
    }

    fn cursor(&self, app: &AppId) -> Option<u64> {
        self.state.cursor(app)
    }

    fn record_view(&mut self, model: &AppModel) {
        self.state.record_view(model);
    }

    fn current_app(&self) -> Option<AppId> {
        self.state.current_app()
    }

    fn set_current_app(&mut self, app: &AppId) {
        self.state.set_current_app(app);
    }

    fn notes(&self) -> Vec<String> {
        self.state.notes()
    }

    fn add_note(&mut self, text: &str) -> Result<usize, SessionError> {
        self.state.add_note(text)
    }

    fn clear_notes(&mut self) {
        self.state.clear_notes();
    }

    fn commit(&mut self) -> Result<(), SessionError> {
        self.commits += 1;
        if self.fail_commit {
            return Err(SessionError::Storage {
                message: "disk full".into(),
            });
        }
        self.state.commit()
    }
}

#[test]
fn commits_refs_printed_by_locate_ambiguous_errors() {
    let app = AppId {
        pid: 42,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1_700_000_000_000,
    };
    let mut session = RecordingSession::default();
    session.set_current_app(&app);
    let control = |id: u64, name: &str| {
        json!({
            "type": "control", "id": id, "stable": {"key": format!("k{id}")},
            "role": "button", "name": name, "state": {"visible": true}
        })
    };
    let engine = ReplayEngine::new(Recording::new(vec![
        RecordedCall {
            call: EngineCall::Read {
                app: app.clone(),
                scope: None,
            },
            result: RecordedResult::Err {
                error: EngineError {
                    code: RefusalCode::LocateAmbiguous,
                    message: "choose a control".into(),
                    candidates: vec![NodeId(10), NodeId(20)],
                    details: None,
                },
            },
        },
        RecordedCall {
            call: EngineCall::Model {
                app: app.clone(),
                window: None,
            },
            result: RecordedResult::Ok {
                value: json!({
                    "app": app,
                    "version": 7,
                    "windows": [{
                        "id": 1, "kind": "window", "title": "Window", "on_screen": true,
                        "body": {"id": 2, "kind": "group", "items": [control(10, "One"), control(20, "Two")]}
                    }]
                }),
            },
        },
    ]));
    let deadline = Deadline::standard().unwrap();
    let mut context = VerbContext {
        engine: &engine,
        session: &mut session,
        deadline: &deadline,
        app: None,
    };
    let error = execute_verb(Verb::Read(None), &mut context).unwrap_err();
    assert_eq!(error.code, "locate_ambiguous");
    assert_eq!(error.details.unwrap()["candidates"], json!(["e1", "e2"]));
    assert_eq!(session.commits, 1);
    assert_eq!(
        session.owner(RefNumber(2)),
        Some(RefOwner {
            app,
            id: NodeId(20),
        })
    );
    assert_eq!(engine.remaining(), 0);
}

#[test]
fn a_failed_commit_replaces_the_reply_with_the_storage_error() {
    let app = AppId {
        pid: 42,
        name: "Editor".into(),
        bundle_id: None,
        started_ms: 1_700_000_000_000,
    };
    let mut session = RecordingSession {
        fail_commit: true,
        ..RecordingSession::default()
    };
    session.set_current_app(&app);
    let engine = ReplayEngine::new(Recording::new(vec![RecordedCall {
        call: EngineCall::Read {
            app: app.clone(),
            scope: None,
        },
        result: RecordedResult::Ok {
            value: json!("the window's text"),
        },
    }]));
    let deadline = Deadline::standard().unwrap();
    let mut context = VerbContext {
        engine: &engine,
        session: &mut session,
        deadline: &deadline,
        app: None,
    };
    let error = execute_verb(Verb::Read(None), &mut context).unwrap_err();
    assert!(error.message.contains("disk full"), "{}", error.message);
    assert_eq!(session.commits, 1);
    assert_eq!(engine.remaining(), 0);
}
