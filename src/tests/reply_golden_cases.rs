use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use agent_desktop_core::SessionState;
use serde::Deserialize;
use serde_json::Value;

const REQUIRED_CASES: &[&str] = &[
    "action-app-quit",
    "action-cap-12",
    "action-cap-13",
    "action-cap-800",
    "action-churn",
    "action-click",
    "action-closed-window-full",
    "action-delta-records",
    "action-first-look",
    "action-opened-menu",
    "action-opened-sheet",
    "action-double-click",
    "action-right-click",
    "action-not-delivered",
    "action-closed-menu",
    "action-window-off-screen",
    "action-window-kind",
    "action-scroll-at-end",
    "action-scroll-did-not-move",
    "action-scroll-did-not-move-at-end",
    "action-type-implicit",
    "error-perm-denied",
    "error-app-unresponsive",
    "error-action-not-supported",
    "error-action-failed",
    "error-invalid-args",
    "error-window-not-found",
    "action-receipts",
    "action-reorder-outside-cap",
    "action-settle-cap",
    "action-settle-deadline",
    "action-settle-cap-long-timeout",
    "action-too-many-changes",
    "action-view-unavailable",
    "do-fails-mid-batch",
    "do-notes",
    "do-success",
    "error-app-not-found",
    "error-element-disabled",
    "error-internal",
    "error-locate-ambiguous",
    "error-locate-not-found",
    "error-menu-path-not-found",
    "error-platform-not-supported",
    "error-policy-pointer",
    "error-ref-other-app",
    "error-stale-ref",
    "error-stale-ref-engine",
    "action-history-gone",
    "error-deadline-before-send",
    "error-element-hidden",
    "error-element-not-pressable",
    "error-element-readonly",
    "error-element-zero-size",
    "error-locate-ambiguous-preresolve",
    "error-locate-nth-out-of-range",
    "error-locate-scope-not-found",
    "error-not-editable",
    "error-option-ambiguous",
    "error-option-unavailable",
    "error-ref-malformed",
    "error-target-kind-check-button",
    "error-target-kind-notes",
    "error-target-kind-select-button",
    "error-timeout",
    "note-eviction",
    "target-kind-fill-menu",
    "wait-met",
    "wait-opened-records",
    "wait-overflow",
    "wait-met-delta",
    "wait-timeout-gone",
    "wait-timeout-delta",
    "wait-timeout-state",
    "wait-timeout-text",
    "wait-timeout-window",
];

#[derive(Deserialize)]
struct ReplyFixture {
    command: Vec<String>,
    #[serde(default)]
    stdin: Option<String>,
    #[serde(default)]
    exit: Option<i32>,
    session: ReplySession,
    recording: Value,
}

#[derive(Deserialize)]
struct ReplyRef {
    #[serde(flatten)]
    owner: agent_desktop_core::RefOwner,
    #[serde(default)]
    identity: Option<String>,
}

#[derive(Deserialize)]
struct ReplySession {
    current_app: Option<agent_desktop_core::AppId>,
    #[serde(default)]
    refs: Vec<ReplyRef>,
    #[serde(default)]
    models: Vec<agent_desktop_core::AppModel>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    cursor: Option<u64>,
}

fn fresh_home() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "deskref-reply-golden-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn run(path: &Path) -> (Output, Option<i32>) {
    let fixture: ReplyFixture =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let home = fresh_home();
    {
        let mut session = agent_desktop_core::DiskSessionState::open(
            &home,
            "default",
            agent_desktop_core::Deadline::standard().unwrap(),
        )
        .unwrap();
        if let Some(app) = &fixture.session.current_app {
            session.set_current_app(app);
            if let Some(cursor) = fixture.session.cursor {
                session.set_cursor(app, cursor);
            }
        }
        for reference in &fixture.session.refs {
            let number = session.number(&reference.owner);
            if let Some(identity) = &reference.identity {
                session.remember_ref_identity(number, identity.clone());
            }
        }
        for model in &fixture.session.models {
            session.remember_model(model);
        }
        for note in &fixture.session.notes {
            session.add_note(note).unwrap();
        }
        session.commit().unwrap();
    }
    let recording = home.join("recording.json");
    std::fs::write(&recording, fixture.recording.to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_agent-desktop"));
    command
        .env("DESKREF_HOME", &home)
        .env("DESKREF_ENGINE", format!("replay:{}", recording.display()))
        .args(&fixture.command[1..]);
    let output = if let Some(stdin) = fixture.stdin {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    } else {
        command.output().unwrap()
    };
    (output, fixture.exit)
}

#[test]
fn reply_goldens_match_process_stdout_byte_for_byte() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/golden-2.0/replies");
    let mut paths: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort_unstable();
    let update = std::env::var_os("UPDATE_REPLY_GOLDENS").is_some();
    for required in REQUIRED_CASES {
        let missing = folder.join(format!("{required}.json"));
        assert!(missing.exists(), "required golden {required} is absent");
    }
    assert!(!paths.is_empty());
    for path in paths {
        let (output, exit) = run(&path);
        if update {
            std::fs::write(path.with_extension("txt"), &output.stdout).unwrap();
        } else {
            assert_eq!(output.status.code(), exit.or(Some(0)), "{}", path.display());
            assert_eq!(
                output.stdout,
                std::fs::read(path.with_extension("txt")).unwrap(),
                "{}",
                path.display()
            );
        }
        assert!(output.stderr.is_empty(), "{}", path.display());
    }
}
