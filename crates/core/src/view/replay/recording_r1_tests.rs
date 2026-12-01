use std::path::Path;

use super::Recording;
use crate::Deadline;
use crate::contract::engine::Engine;
use crate::view::replay::engine_call::EngineCall;
use crate::view::replay::replay_engine::ReplayEngine;

fn r1_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden-2.0/r1")
}

#[test]
fn every_r1_mac_recording_parses_and_replays_its_observation() {
    let mut seen = 0;
    for entry in std::fs::read_dir(r1_dir()).expect("tests/golden-2.0/r1") {
        let path = entry.expect("entry").path();
        if !path.to_string_lossy().ends_with(".recording.json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read");
        let recording = Recording::from_json(&text)
            .unwrap_or_else(|err| panic!("{}: {}", path.display(), err.message));
        let Some(first) = recording.calls.first() else {
            panic!("{}: no calls", path.display());
        };
        let EngineCall::Observe { app, window, since } = first.call.clone() else {
            panic!("{}: first call is not observe", path.display());
        };
        let engine = ReplayEngine::new(recording);
        let deadline = Deadline::after(5_000).expect("deadline");
        let observation = engine
            .observe(&app, window, since, &deadline)
            .unwrap_or_else(|err| panic!("{}: {}", path.display(), err.message));
        assert!(!observation.model.windows.is_empty(), "{}", path.display());
        seen += 1;
    }
    assert!(seen > 0, "no recordings under tests/golden-2.0/r1");
}

#[test]
fn no_r1_recording_names_the_capture_machine_or_its_user() {
    let forbidden = ["xnu", "xnulinux", "VirtualMac"];
    for entry in std::fs::read_dir(r1_dir()).expect("tests/golden-2.0/r1") {
        let path = entry.expect("entry").path();
        let text = std::fs::read_to_string(&path).expect("read");
        for word in forbidden {
            assert!(!text.contains(word), "{} names {word:?}", path.display());
        }
        for (index, _) in text.match_indices("/Users/") {
            assert!(
                text[index..].starts_with("/Users/user"),
                "{} has a home path other than /Users/user",
                path.display()
            );
        }
    }
}
