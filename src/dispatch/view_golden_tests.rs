use std::path::{Path, PathBuf};

use agent_desktop_core::{
    AppId, MemorySessionState, Recording, RefOwner, ReplayEngine, SessionState,
};
use clap::Parser;
use serde::Deserialize;
use serde_json::Value;

use crate::cli;

use super::*;

#[derive(Deserialize)]
struct Fixture {
    command: Vec<String>,
    session: Session,
    recording: Value,
}

#[derive(Deserialize)]
struct Session {
    current_app: Option<AppId>,
    #[serde(default)]
    refs: Vec<RefOwner>,
    #[serde(default)]
    notes: Vec<String>,
}

fn fixtures() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/golden-2.0/views");
    let mut fixtures: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    fixtures.sort_unstable();
    fixtures
}

fn replay(path: &Path) -> (String, Reply) {
    let source = std::fs::read_to_string(path).unwrap();
    let fixture: Fixture = serde_json::from_str(&source).unwrap();
    let engine = ReplayEngine::new(Recording::from_json(&fixture.recording.to_string()).unwrap());
    let mut session = MemorySessionState::new();
    if let Some(app) = fixture.session.current_app {
        session.set_current_app(&app);
    }
    for owner in &fixture.session.refs {
        session.number(owner);
    }
    for note in &fixture.session.notes {
        session.add_note(note).unwrap();
    }
    let (command, _) = cli::error_context(&fixture.command[1..]);
    let args = cli::Cli::try_parse_from(
        std::iter::once(fixture.command[0].clone().into())
            .chain(cli::text_args(&fixture.command[1..], command)),
    )
    .unwrap();
    let verb = cli::verb(args.command, std::io::empty()).unwrap();
    let reply = execute_verb(
        verb,
        &mut VerbContext {
            engine: &engine,
            deadline: &Deadline::standard().unwrap(),
            app: args.app.as_deref(),
            session: &mut session,
        },
    )
    .unwrap_or_else(|error| panic!("{}: {}: {}", path.display(), error.code, error.message));
    assert_eq!(engine.remaining(), 0, "{}", path.display());
    (command.to_string(), reply)
}

#[test]
fn view_goldens_match_recorded_stdout() {
    let paths = fixtures();
    assert!(
        paths.len() >= 30,
        "expected at least 30 view goldens, got {}",
        paths.len()
    );
    let mut mismatches = Vec::new();
    for path in paths {
        let (_, reply) = replay(&path);
        let actual = reply.text().unwrap();
        let expected_path = path.with_extension("txt");
        let expected = std::fs::read_to_string(&expected_path).unwrap();
        if actual != expected {
            mismatches.push(unified(&expected_path, &expected, &actual));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn view_golden_lines_respect_control_and_form_text_packing() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/golden-2.0/views");
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "txt") {
            continue;
        }
        let content = std::fs::read_to_string(&path).unwrap();
        if !content.starts_with("app ") {
            continue;
        }
        for (index, line) in content.lines().enumerate() {
            if ["app ", "menubar:", "notes:", "-- "]
                .iter()
                .any(|prefix| line.starts_with(prefix))
            {
                continue;
            }
            let at = format!("{}:{}: {line}", path.display(), index + 1);
            let body = line.trim_start();
            let (controls, texts) = packed_items(body.strip_prefix("- ").unwrap_or(body));
            if line.contains(" · ") {
                assert!(
                    controls.iter().any(|(token, role)| {
                        token.chars().count() <= 40
                            && matches!(
                                *role,
                                "textbox"
                                    | "select"
                                    | "checkbox"
                                    | "radio"
                                    | "switch"
                                    | "slider"
                                    | "stepper"
                            )
                    }),
                    "missing short form control at {at}"
                );
            }
            let table_row = body != line
                && texts
                    .iter()
                    .any(|text| text.split(' ').any(|word| word == "|"));
            if !table_row && controls.len() + texts.len() > 1 {
                assert!(line.chars().count() <= 110, "wide packed line at {at}");
                for item in controls.iter().map(|(token, _)| *token).chain(texts) {
                    assert!(
                        item.chars().count() <= 40,
                        "wide packed item {item:?} at {at}"
                    );
                }
            }
        }
    }
}

fn packed_items(line: &str) -> (Vec<(&str, &str)>, Vec<&str>) {
    let mut controls = Vec::new();
    let mut texts = Vec::new();
    let mut start = 0;
    for (open, _) in line.match_indices("[e") {
        if open < start || line[..open].ends_with('\\') {
            continue;
        }
        let tail = &line[open..];
        let Some((reference, rest)) = tail[2..].split_once(' ') else {
            continue;
        };
        if reference.is_empty() || !reference.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let Some((close, _)) = tail
            .match_indices(']')
            .find(|(i, _)| !tail[..*i].ends_with('\\'))
        else {
            continue;
        };
        let role = rest.split([' ', ']']).next().unwrap();
        let mut prose = &line[start..open];
        if start == 0
            && let Some((label, body)) = prose.split_once(": ")
            && !label.contains(" · ")
            && !body.starts_with("· ")
        {
            prose = body;
        }
        push_packed_text(prose, &mut texts);
        start = open + close + 1;
        controls.push((&line[open..start], role));
    }
    push_packed_text(&line[start..], &mut texts);
    (controls, texts)
}

fn push_packed_text<'a>(prose: &'a str, texts: &mut Vec<&'a str>) {
    texts.extend(
        prose
            .split(" · ")
            .map(str::trim)
            .filter(|text| !text.is_empty()),
    );
}

#[test]
fn json_view_uses_the_same_refs_as_the_text_not_the_cut_rows() {
    let cut = fixtures()
        .into_iter()
        .find(|path| path.file_stem().is_some_and(|stem| stem == "cut-list"))
        .unwrap();
    let (command, reply) = replay(&cut);
    let json = reply.json_line(&command);
    assert!(json.starts_with(r#"{"version":"2.0","ok":true,"command":"snap","text":"#));
    let envelope: Value = serde_json::from_str(&json).unwrap();
    let text = reply.text().unwrap();
    assert_eq!(envelope["text"], text.as_ref());
    let items = envelope["data"]["view"]["windows"][0]["body"]["items"][0]["items"]
        .as_array()
        .unwrap();
    for (i, item) in items.iter().enumerate() {
        if i < 12 {
            let reference = format!("e{}", i + 1);
            assert_eq!(item["ref"], reference);
            assert!(text.contains(&format!("[{reference} ")));
        } else {
            assert!(item.get("ref").is_none());
        }
    }
}

#[test]
fn json_view_keeps_the_engine_mask_and_prints_an_empty_secure_value() {
    let path = fixtures()
        .into_iter()
        .find(|path| path.file_stem().is_some_and(|stem| stem == "secure-fields"))
        .unwrap();
    let (_, reply) = replay(&path);
    let data = reply.data();
    let items = data["view"]["windows"][0]["body"]["items"]
        .as_array()
        .unwrap();
    assert_eq!(items[0]["value"], "••••••••");
    assert_eq!(items[1]["value"], "");
    assert_eq!(items[0]["state"]["states"], serde_json::json!(["required"]));
}

fn unified(path: &Path, expected: &str, actual: &str) -> String {
    let before: Vec<_> = expected.split_inclusive('\n').collect();
    let after: Vec<_> = actual.split_inclusive('\n').collect();
    let prefix = before
        .iter()
        .zip(&after)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let start = prefix.saturating_sub(3);
    let end_before = before.len() - suffix;
    let end_after = after.len() - suffix;
    let context = suffix.min(3);
    let start_header = start + 1;
    let path = path.display();
    let mut diff = format!(
        "--- {path}\n+++ {path} (actual)\n@@ -{start_header},{} +{start_header},{} @@\n",
        end_before + context - start,
        end_after + context - start
    );
    for (marker, lines) in [
        (' ', &before[start..prefix]),
        ('-', &before[prefix..end_before]),
        ('+', &after[prefix..end_after]),
        (' ', &before[end_before..end_before + context]),
    ] {
        for line in lines {
            diff.push(marker);
            diff.push_str(line);
            if !line.ends_with('\n') {
                diff.push_str("\n\\ No newline at end of file\n");
            }
        }
    }
    diff
}
