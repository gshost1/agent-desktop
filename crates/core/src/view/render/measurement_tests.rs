use std::path::Path;

use serde_json::json;

use crate::{
    Deadline, Engine, EngineCall, MemorySessionState, RecordedCall, RecordedResult, Recording,
    RecordingEngine, ReplayEngine, SessionState,
    commands::verbs::{context::VerbContext, verb::Verb},
};

use super::{options::Options, picture};

/// The current view includes web text, the toolbar, and the tab bar that legacy `--lines` left out.
const HALF_SIZE_EXCEPTION: &str = "safari-example";

const BASELINES: &[(&str, u32)] = &[
    ("activity-monitor", 25_961),
    ("fixture-app", 5_794),
    ("font-book", 5_059),
    ("system-settings-appearance", 4_339),
    ("finder-applications", 3_314),
    ("electron-visual-studio-code", 3_201),
    ("textedit-menu-format", 1_912),
    ("textedit-save-sheet-window", 1_314),
    ("safari-menu-file", 707),
    ("calculator", 649),
    ("safari-example", 472),
    ("textedit-document", 296),
    ("textedit-save-sheet", 253),
];

#[test]
fn view_token_and_find_read_costs_on_the_r1_mac_captures() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden-2.0/r1");
    let mut sizes = Vec::new();
    let mut failures = Vec::new();
    let deadline = Deadline::standard().unwrap();
    println!(
        "{:<30} {:>10} {:>8} {:>8} {:>10} {:>12}",
        "fixture", "est tokens", "1.6", "ratio", "find calls", "model bytes"
    );
    for &(fixture, previous) in BASELINES {
        let raw =
            std::fs::read_to_string(fixtures.join(format!("{fixture}.recording.json"))).unwrap();
        let recording = Recording::from_json(&raw).unwrap();
        let EngineCall::Observe { app, window, since } = recording.calls[0].call.clone() else {
            panic!("{fixture}: expected observe");
        };
        let engine = ReplayEngine::new(recording);
        let observation = engine.observe(&app, window, since, &deadline).unwrap();
        assert_eq!(engine.remaining(), 0, "{fixture}");
        let mut state = MemorySessionState::new();
        let (view, _) = picture::render(&observation.model, &mut state, &[], Options::default());
        let tokens = view.chars().count() as f64 / 3.6;
        let ratio = tokens / f64::from(previous);
        if ratio > 0.5 && fixture != HALF_SIZE_EXCEPTION {
            failures.push(format!("{fixture}: {tokens:.1} > half of {previous}"));
        }
        sizes.push(tokens);

        let model_bytes = serde_json::to_vec(&observation.model).unwrap().len();
        let text = "sample text".to_string();
        let engine = RecordingEngine::new(ReplayEngine::new(Recording::new(vec![
            RecordedCall {
                call: EngineCall::Search {
                    app: app.clone(),
                    text: text.clone(),
                    role: None,
                },
                result: RecordedResult::Ok {
                    value: json!({ "hits": [] }),
                },
            },
            RecordedCall {
                call: EngineCall::Model {
                    app: app.clone(),
                    window: None,
                },
                result: RecordedResult::Ok {
                    value: json!(observation.model),
                },
            },
        ])));
        state.set_current_app(&app);
        let mut ctx = VerbContext {
            engine: &engine,
            session: &mut state,
            deadline: &deadline,
            app: None,
        };
        Verb::Find { text, role: None }.execute(&mut ctx).unwrap();
        let calls = engine.recording();
        let methods: Vec<_> = calls.calls.iter().map(|call| call.call.method()).collect();
        assert_eq!(methods, ["search", "model"], "{fixture}");
        assert!(
            matches!(calls.calls[1].result, RecordedResult::Ok { .. }),
            "{fixture}"
        );
        println!(
            "{fixture:<30} {tokens:>10.1} {previous:>8} {ratio:>8.3} {:>10} {model_bytes:>12}",
            methods.len()
        );
    }
    sizes.sort_by(f64::total_cmp);
    let p50 = sizes[(sizes.len() * 50).div_ceil(100) - 1];
    let p90 = sizes[(sizes.len() * 90).div_ceil(100) - 1];
    println!("p50: {p50:.1}; p90: {p90:.1}");
    assert!(p50 <= 1_200.0, "p50: {p50}");
    assert!(p90 <= 4_000.0, "p90: {p90}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
