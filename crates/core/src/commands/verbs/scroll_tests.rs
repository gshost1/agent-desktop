use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::json;

use crate::wait::deadline::{VirtualClock, sleep};
use crate::{
    ActionOutcome, AppId, ChangeSet, Deadline, Delivery, Engine, EngineAction, EngineError,
    MemorySessionState, NodeId, Readback, Reply, SearchHit, SearchOut, SessionState, Settle,
    Target, Truncation, VerbError, WINDOW_INVENTORY_TIMEOUT_KIND, WindowKind, WindowSummary,
};

use super::super::{scroll_direction::ScrollDirection, test_support::app, verb::Verb};

struct SearchSequenceEngine {
    searches: Mutex<VecDeque<SearchOut>>,
    fallback: SearchOut,
    moved: bool,
    readbacks: Mutex<VecDeque<(bool, bool)>>,
    consume_deadline: bool,
    actions: Mutex<usize>,
    search_calls: Mutex<usize>,
}

impl SearchSequenceEngine {
    fn new(searches: Vec<SearchOut>, fallback: SearchOut, moved: bool) -> Self {
        Self {
            searches: Mutex::new(searches.into()),
            fallback,
            moved,
            readbacks: Mutex::new(VecDeque::new()),
            consume_deadline: false,
            actions: Mutex::new(0),
            search_calls: Mutex::new(0),
        }
    }

    fn consuming_deadline(mut self) -> Self {
        self.consume_deadline = true;
        self
    }

    fn with_readbacks(mut self, readbacks: Vec<(bool, bool)>) -> Self {
        self.readbacks = Mutex::new(readbacks.into());
        self
    }

    fn actions(&self) -> usize {
        *self.actions.lock().unwrap()
    }

    fn search_calls(&self) -> usize {
        *self.search_calls.lock().unwrap()
    }
}

impl Engine for SearchSequenceEngine {
    fn windows(
        &self,
        _app: &AppId,
        _deadline: &Deadline,
    ) -> Result<Vec<WindowSummary>, EngineError> {
        Ok(vec![WindowSummary {
            id: NodeId(10),
            kind: WindowKind::Window,
            title: "Window".into(),
            on_screen: true,
            focused: true,
        }])
    }

    fn act(
        &self,
        _app: &AppId,
        _target: &Target,
        _action: &EngineAction,
        deadline: &Deadline,
    ) -> Result<ActionOutcome, EngineError> {
        let mut actions = self.actions.lock().unwrap();
        *actions += 1;
        let version = *actions as u64;
        if self.consume_deadline {
            sleep(deadline.remaining());
        }
        Ok(ActionOutcome {
            target: NodeId(10),
            delivery: Delivery::Delivered,
            settle: Settle::Quiet { ms: 0 },
            changes: ChangeSet {
                from: version - 1,
                to: version,
                records: vec![],
                churn: vec![],
                overflow: false,
            },
            model: None,
            readback: Some({
                let (moved, at_end) = self
                    .readbacks
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or((self.moved, false));
                Readback::Scroll { moved, at_end }
            }),
        })
    }

    fn search(
        &self,
        _app: &AppId,
        _text: &str,
        _role: Option<&str>,
        _deadline: &Deadline,
    ) -> Result<SearchOut, EngineError> {
        *self.search_calls.lock().unwrap() += 1;
        let mut searches = self.searches.lock().unwrap();
        Ok(searches
            .pop_front()
            .unwrap_or_else(|| self.fallback.clone()))
    }
}

#[test]
fn scroll_until_retries_a_truncated_empty_search_before_scrolling_again() {
    let app = app(1, "Editor");
    let engine =
        SearchSequenceEngine::new(vec![truncated_empty(), visible_hit()], visible_hit(), true);
    let deadline = Deadline::standard().unwrap();

    let reply = scroll_until(&engine, &app, &deadline).unwrap();

    assert!(reply.data()["outcome"].is_object());
    assert_eq!(engine.actions(), 1);
    assert_eq!(engine.search_calls(), 2);
}

#[test]
fn scroll_until_fails_retryably_when_search_stays_truncated_to_the_deadline() {
    let clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let engine = SearchSequenceEngine::new(vec![], truncated_empty(), true);
    let deadline = Deadline::after(110).unwrap();

    let error = scroll_until(&engine, &app, &deadline).unwrap_err();

    assert_eq!(error.code, "timeout");
    assert_eq!(error.message, "the time limit ran out while reading Editor");
    assert_eq!(
        error.details,
        Some(json!({
            "kind": WINDOW_INVENTORY_TIMEOUT_KIND,
            "retryable": true,
        }))
    );
    assert_eq!(engine.actions(), 1);
    assert_eq!(engine.search_calls(), 3);
    assert_eq!(clock.elapsed(), Duration::from_millis(110));
}

#[test]
fn scroll_until_retries_a_truncated_search_before_trusting_a_hidden_hit() {
    let _clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let engine = SearchSequenceEngine::new(
        vec![truncated_hidden_hit(), visible_hit()],
        visible_hit(),
        true,
    );
    let deadline = Deadline::after(110).unwrap();

    let reply = scroll_until(&engine, &app, &deadline).unwrap();

    assert!(reply.data()["outcome"].is_object());
    assert_eq!(engine.actions(), 1);
    assert_eq!(engine.search_calls(), 2);
    assert_eq!(_clock.elapsed(), Duration::from_millis(50));
}

#[test]
fn scroll_until_keeps_scrolling_when_a_complete_search_proves_only_a_hidden_hit() {
    let _clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let engine = SearchSequenceEngine::new(
        vec![complete_hidden_hit(), visible_hit()],
        visible_hit(),
        true,
    );
    let deadline = Deadline::after(110).unwrap();

    let reply = scroll_until(&engine, &app, &deadline).unwrap();

    assert!(reply.data()["outcome"].is_object());
    assert_eq!(engine.actions(), 2);
    assert_eq!(engine.search_calls(), 2);
}

#[test]
fn scroll_until_reports_movement_from_any_step_with_the_final_end_state() {
    let app = app(1, "Editor");
    let engine = SearchSequenceEngine::new(vec![], no_hit(), false)
        .with_readbacks(vec![(true, false), (false, true)]);
    let deadline = Deadline::standard().unwrap();

    let reply = scroll_until(&engine, &app, &deadline).unwrap();

    let text = reply.text().unwrap();
    assert!(text.starts_with("ok scroll down: at end\n"), "{text}");
    assert!(!text.contains("did not move"), "{text}");
    assert_eq!(engine.actions(), 2);
}

#[test]
fn scroll_until_reports_the_observed_incomplete_read_reason() {
    let clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let engine = SearchSequenceEngine::new(
        vec![],
        truncated_empty_with_reason("snapshot_incomplete"),
        true,
    );
    let deadline = Deadline::after(110).unwrap();

    let error = scroll_until(&engine, &app, &deadline).unwrap_err();

    assert_eq!(error.code, "timeout");
    assert_eq!(error.message, "the time limit ran out while reading Editor");
    assert_eq!(
        error.details,
        Some(json!({
            "kind": "incomplete_read_deadline",
            "reason": "snapshot_incomplete",
            "nodes_read": 37,
            "retryable": true,
        }))
    );
    assert_eq!(engine.actions(), 1);
    assert_eq!(engine.search_calls(), 3);
    assert_eq!(clock.elapsed(), Duration::from_millis(110));
}

#[test]
fn scroll_until_reports_a_plain_deadline_when_no_search_ran() {
    let clock = VirtualClock::freeze();
    let app = app(1, "Editor");
    let engine = SearchSequenceEngine::new(vec![], visible_hit(), true).consuming_deadline();
    let deadline = Deadline::after(110).unwrap();

    let error = scroll_until(&engine, &app, &deadline).unwrap_err();

    assert_eq!(error.code, "timeout");
    assert_eq!(error.message, "the time limit ran out while reading Editor");
    let details = error.details.unwrap();
    assert_eq!(details["kind"], "deadline");
    assert_eq!(details["timeout_ms"], 110);
    assert_eq!(details["elapsed_ms"], 110);
    assert!(details.get("retryable").is_none());
    assert_eq!(engine.actions(), 1);
    assert_eq!(engine.search_calls(), 0);
    assert_eq!(clock.elapsed(), Duration::from_millis(110));
}

fn scroll_until(
    engine: &SearchSequenceEngine,
    app: &AppId,
    deadline: &Deadline,
) -> Result<Reply, VerbError> {
    let mut state = MemorySessionState::new();
    state.set_current_app(app);
    let mut ctx = super::super::context::VerbContext {
        engine,
        session: &mut state,
        deadline,
        app: None,
    };
    Verb::Scroll {
        direction: ScrollDirection::Down,
        until: Some("Stop".into()),
        to_end: false,
    }
    .execute(&mut ctx)
}

fn no_hit() -> SearchOut {
    SearchOut {
        hits: vec![],
        truncated: None,
    }
}

fn truncated_empty() -> SearchOut {
    truncated_empty_with_reason("core_graphics_window_inventory_stalled")
}

fn truncated_empty_with_reason(reason: &str) -> SearchOut {
    SearchOut {
        hits: vec![],
        truncated: Some(Truncation {
            nodes_read: 37,
            reason: reason.into(),
        }),
    }
}

fn truncated_hidden_hit() -> SearchOut {
    let mut out = complete_hidden_hit();
    out.truncated = Some(Truncation {
        nodes_read: 37,
        reason: "core_graphics_window_inventory_stalled".into(),
    });
    out
}

fn complete_hidden_hit() -> SearchOut {
    let mut out = visible_hit();
    out.hits[0].visible = false;
    out
}

fn visible_hit() -> SearchOut {
    SearchOut {
        hits: vec![SearchHit {
            id: Some(NodeId(44)),
            text: "Stop".into(),
            path: vec![],
            expander: None,
            visible: true,
        }],
        truncated: None,
    }
}
