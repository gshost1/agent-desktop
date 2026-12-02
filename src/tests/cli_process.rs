use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "reply_golden_cases.rs"]
mod reply_golden_cases;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

fn fresh_home() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "deskref-home-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home
}

fn deskref_at(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_agent-desktop"));
    command
        .env("DESKREF_HOME", home)
        .env_remove("DESKREF_ENGINE")
        .env_remove("DESKREF_SESSION")
        .env_remove("DESKREF_POINTER");
    command
}

fn deskref() -> Command {
    deskref_at(&fresh_home())
}

fn reply(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

fn replay(recording: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/golden-2.0/replay")
        .join(recording);
    format!("replay:{}", path.display())
}

#[test]
fn usage_is_byte_exact_and_within_budget() {
    let output = deskref().output().unwrap();
    let expected = include_bytes!("../../tests/golden-2.0/replay/usage.txt");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout.as_slice(), expected);
    assert!(output.stdout.len() <= 1_500);
    assert!(output.stderr.is_empty());
}

#[test]
fn help_and_version_use_deskref() {
    let help = deskref().args(["click", "--help"]).output().unwrap();
    let more = deskref().args(["help", "more"]).output().unwrap();
    let version = deskref().arg("--version").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("deskref click"));
    assert!(help.contains("--double"));
    assert_eq!(more.status.code(), Some(0));
    let more = String::from_utf8(more.stdout).unwrap();
    assert!(more.contains("drag T to T2"));
    assert!(more.contains("snap --png FILE"));
    assert!(more.contains("--pointer"));
    assert!(more.contains("DESKREF_POINTER=1"));
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(version.stdout).unwrap(),
        concat!("deskref ", env!("CARGO_PKG_VERSION"), "\n")
    );
}

#[test]
fn pointer_flag_runs_the_command_and_a_bad_deskref_pointer_is_usage() {
    let allowed = deskref()
        .env("DESKREF_ENGINE", replay("open.json"))
        .args(["--pointer", "open", "Editor", "--json"])
        .output()
        .unwrap();
    assert_eq!(allowed.status.code(), Some(0));
    assert_eq!(reply(&allowed)["ok"], true);

    let by_env = deskref()
        .env("DESKREF_ENGINE", replay("open.json"))
        .env("DESKREF_POINTER", "1")
        .args(["open", "Editor", "--json"])
        .output()
        .unwrap();
    assert_eq!(by_env.status.code(), Some(0));

    let bad = deskref()
        .env("DESKREF_ENGINE", replay("open.json"))
        .env("DESKREF_POINTER", "yes")
        .args(["open", "Editor", "--json"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert_eq!(reply(&bad)["error"]["code"], "usage");
    assert!(
        reply(&bad)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("DESKREF_POINTER")
    );
}

#[test]
fn reports_exit_codes_for_engine_and_usage_errors() {
    let home = fresh_home();
    let refusal = json!({
        "contract_version": agent_desktop_core::CONTRACT_VERSION,
        "calls": [{
            "call": {"method": "launch", "name": "Editor"},
            "result": "err",
            "error": {"code": "platform_not_supported", "message": "launch is not supported on this platform"}
        }]
    });
    let recording = home.join("refusal.json");
    std::fs::write(&recording, refusal.to_string()).unwrap();
    let error = deskref_at(&home)
        .env("DESKREF_ENGINE", format!("replay:{}", recording.display()))
        .args(["--json", "open", "Editor"])
        .output()
        .unwrap();
    assert_eq!(error.status.code(), Some(1));
    assert_eq!(reply(&error)["error"]["code"], "platform_not_supported");
    assert!(error.stderr.is_empty());

    let usage = deskref().args(["click", "--json"]).output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
    assert_eq!(reply(&usage)["error"]["code"], "usage");
    assert_eq!(reply(&usage)["command"], "click");

    let resident = deskref()
        .env("DESKREF_ENGINE", "resident")
        .arg("snap")
        .output()
        .unwrap();
    assert_eq!(resident.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(resident.stdout).unwrap(),
        "error usage: engine \"resident\" is not built yet\nhint: deskref --help\n"
    );
    assert!(resident.stderr.is_empty());

    if !cfg!(target_os = "macos") {
        let legacy = deskref()
            .env("DESKREF_ENGINE", "legacy")
            .args(["snap", "--json"])
            .output()
            .unwrap();
        assert_eq!(legacy.status.code(), Some(1));
        assert_eq!(reply(&legacy)["error"]["code"], "platform_not_supported");
    }
}

#[test]
fn open_replays_through_the_engine_and_both_output_modes_agree() {
    let run = |args: &[&str]| {
        deskref()
            .env("DESKREF_ENGINE", replay("open.json"))
            .args(args)
            .output()
            .unwrap()
    };
    let compact = run(&["open", "Editor", "--json"]);
    let text = run(&["--session", "caller", "open", "Editor"]);
    assert_eq!(compact.status.code(), Some(0));
    assert_eq!(text.status.code(), Some(0));
    let value = reply(&compact);
    assert_eq!(text.stdout, value["text"].as_str().unwrap().as_bytes());
    assert_eq!(value["version"], "2.0");
    assert_eq!(value["ok"], true);
    assert_eq!(value["command"], "open");
    let control = &value["data"]["view"]["windows"][0]["body"]["items"][0];
    assert_eq!(control["name"], "Save");
    assert_eq!(control["ref"], "e1");
    assert!(compact.stdout.windows(2).all(|pair| pair != b"\n "));
    assert!(text.stdout.windows(3).any(|part| part == b"[e1"));
}

fn script(text: &str, engine: &str) -> Output {
    let mut child = deskref()
        .env("DESKREF_ENGINE", engine)
        .args(["do", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn do_accepts_a_single_step_without_stdin() {
    let output = deskref()
        .args(["do", "note", "one", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let value = reply(&output);
    assert_eq!(value["data"]["steps"].as_array().unwrap().len(), 1);
    assert_eq!(value["data"]["steps"][0]["command"], "note");
    assert_eq!(value["data"]["steps"][0]["data"]["notes"], json!(["one"]));
}

#[test]
fn do_parses_the_entire_script_before_starting_the_engine() {
    let output = script("open Editor\n# comment\ndrag e1\n", "legacy");
    assert_eq!(output.status.code(), Some(2));
    let value = reply(&output);
    assert_eq!(value["error"]["code"], "usage");
    assert!(
        value["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("line 3:")
    );
    assert_eq!(value["error"]["details"], Value::Null);
}

#[test]
fn type_sends_literal_hyphen_text() {
    let output = deskref()
        .env("DESKREF_ENGINE", replay("type_hyphen.json"))
        .args(["type", "-hello", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        reply(&output)["data"]["outcome"]["delivery"]["type"],
        "delivered"
    );
}

#[test]
fn fill_sends_literal_negative_text_to_the_ref() {
    let output = script("open Editor\nfill e5 -5\n", &replay("fill_hyphen.json"));
    assert_eq!(output.status.code(), Some(0));
    let value = reply(&output);
    let fill = &value["data"]["steps"][1];
    assert_eq!(fill["command"], "fill");
    assert_eq!(fill["data"]["outcome"]["target"], 16);
    assert_eq!(fill["data"]["outcome"]["delivery"]["type"], "delivered");
}

#[test]
fn find_searches_for_literal_hyphen_text() {
    let output = deskref()
        .env("DESKREF_ENGINE", replay("find_hyphen.json"))
        .args(["--json", "find", "-x"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(reply(&output)["data"]["hits"][0]["text"], "-x");
}

#[test]
fn do_refuses_a_menu_read_before_any_step_runs() {
    let output = script(
        "open Editor\nread menu \"File > Open\"\n",
        &replay("open.json"),
    );
    assert_eq!(output.status.code(), Some(2));
    let value = reply(&output);
    assert_eq!(value["error"]["code"], "usage");
    assert_eq!(
        value["error"]["message"],
        "line 2: this target requires a ref or control name, not a menu path"
    );
    assert_eq!(value["error"]["details"], Value::Null);
}

#[test]
fn rejects_menu_targets_for_model_verbs_before_selecting_an_engine() {
    for args in [
        ["read", "menu", "File > Open"].as_slice(),
        &["scroll", "menu", "File > Open"],
        &["snap", "--root", "menu", "File > Open"],
    ] {
        let output = deskref()
            .env("DESKREF_ENGINE", "legacy")
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        let value = reply(&output);
        assert_eq!(value["error"]["code"], "usage");
        assert_eq!(
            value["error"]["message"],
            "this target requires a ref or control name, not a menu path"
        );
    }
}

#[test]
fn do_shares_the_ref_book_and_reports_the_first_failed_step() {
    let output = script(
        "open Editor\nnote 'remember this'\nclick e2\nnote --clear\n",
        &replay("open.json"),
    );
    assert_eq!(output.status.code(), Some(1));
    let value = reply(&output);
    assert_eq!(value["error"]["code"], "stale_ref");
    assert_eq!(value["error"]["details"]["failed_step"], 3);
    let steps = value["error"]["details"]["steps_done"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(
        steps[0]["view"]["windows"][0]["body"]["items"][0]["ref"],
        "e1"
    );
    assert_eq!(steps[1]["notes"], json!(["remember this"]));
}

#[test]
fn refs_from_one_command_resolve_in_the_next_through_the_disk_session() {
    let home = fresh_home();
    let first = deskref_at(&home)
        .env("DESKREF_ENGINE", replay("open.json"))
        .args(["open", "Editor", "--json"])
        .output()
        .unwrap();
    assert_eq!(first.status.code(), Some(0));
    let opened = reply(&first);
    assert_eq!(
        opened["data"]["view"]["windows"][0]["body"]["items"][0]["ref"],
        "e1"
    );
    let app = json!({"pid": 42, "name": "Editor", "started_ms": 1_700_000_000_000_u64});
    let click = json!({
        "contract_version": agent_desktop_core::CONTRACT_VERSION,
        "calls": [{
            "call": {"method": "act", "app": app, "target": {"type": "id", "id": 12},
                     "action": {"type": "click", "count": 1, "button": "left"}},
            "result": "ok",
            "value": {"target": 12, "delivery": {"type": "delivered"}, "settle": {"type": "quiet", "ms": 1},
                      "changes": {"from": 7, "to": 8, "records": []}}
        }]
    });
    let recording = home.join("click.json");
    std::fs::write(&recording, click.to_string()).unwrap();
    let second = deskref_at(&home)
        .env("DESKREF_ENGINE", format!("replay:{}", recording.display()))
        .args(["click", "e1", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        second.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&second.stdout)
    );
    assert_eq!(reply(&second)["data"]["outcome"]["target"], 12);
    let other_session = deskref_at(&home)
        .env("DESKREF_ENGINE", format!("replay:{}", recording.display()))
        .args(["click", "e1", "--session", "other", "--json"])
        .output()
        .unwrap();
    assert_eq!(reply(&other_session)["error"]["code"], "stale_ref");
}

#[test]
fn a_bad_session_id_is_a_usage_error_and_touches_nothing() {
    let home = fresh_home();
    let output = deskref_at(&home)
        .env("DESKREF_ENGINE", replay("open.json"))
        .args(["open", "Editor", "--session", "Work", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(reply(&output)["error"]["code"], "usage");
    assert!(!home.join("sessions").exists());
}
