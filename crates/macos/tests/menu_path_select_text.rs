//! Real-app checks for menu-path presses and text selection. They drive TextEdit, so they are ignored by default;
//! run them on a Mac with Accessibility granted:
//! `cargo test -p agent-desktop-macos --test menu_path_select_text -- --ignored --test-threads=1`

use agent_desktop_core::actions::menu_path_request::MenuPathRequest;
use agent_desktop_core::actions::select_text_request::SelectTextRequest;
use agent_desktop_core::{
    ActionOps, Deadline, DeliverySemantics, ErrorCode, IdentityPredicate, LocatorMaterialization,
    LocatorQuery, LocatorResolveRequest, LocatorSelection, ObservationOps, ObservationRoot,
    ProcessId, WindowFilter, WindowInfo, resolve_query,
};
use agent_desktop_macos::MacOSAdapter;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const FIXTURE_TEXT: &str = "alpha beta alpha gamma";

fn deadline() -> Deadline {
    Deadline::after(8000).unwrap()
}

fn fixture() -> PathBuf {
    let path = std::env::temp_dir().join("d2-menu-select-fixture.txt");
    std::fs::write(&path, FIXTURE_TEXT).unwrap();
    path
}

fn open_fixture(adapter: &MacOSAdapter) -> (ProcessId, WindowInfo) {
    let path = fixture();
    let status = Command::new("open")
        .args(["-a", "TextEdit"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(250));
        let filter = WindowFilter {
            focused_only: false,
            app: Some("TextEdit".into()),
        };
        if let Ok(windows) = adapter.list_windows(&filter, deadline()) {
            if let Some(window) = windows
                .into_iter()
                .find(|window| window.title.contains(&name))
            {
                return (window.pid, window);
            }
        }
    }
    panic!("TextEdit did not show the fixture window");
}

fn request(pid: ProcessId, path: &[&str]) -> MenuPathRequest {
    MenuPathRequest {
        pid,
        segments: path.iter().map(|segment| segment.to_string()).collect(),
    }
}

fn window_count(adapter: &MacOSAdapter) -> usize {
    let filter = WindowFilter {
        focused_only: false,
        app: Some("TextEdit".into()),
    };
    adapter.list_windows(&filter, deadline()).unwrap().len()
}

#[test]
#[ignore = "drives TextEdit; run on a Mac with --ignored"]
fn menu_paths_press_resolved_items_and_refuse_bad_segments_before_pressing() {
    let adapter = MacOSAdapter::new();
    let (pid, _) = open_fixture(&adapter);
    let before = window_count(&adapter);
    adapter
        .press_menu_path(&request(pid, &["File", "New"]), deadline())
        .unwrap();
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(window_count(&adapter), before + 1);

    let missing = adapter
        .press_menu_path(&request(pid, &["File", "No Such Item"]), deadline())
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::ElementNotFound);
    assert_eq!(missing.disposition, DeliverySemantics::not_delivered());
    let details = missing.details.unwrap();
    assert_eq!(details["kind"], "menu_path_not_found");
    assert!(!details["available"].as_array().unwrap().is_empty());

    let ellipsis =
        adapter.press_menu_path(&request(pid, &["format", "font", "show fonts"]), deadline());
    assert!(ellipsis.is_ok(), "{ellipsis:?}");
    std::thread::sleep(Duration::from_millis(500));
    let _ = adapter.press_menu_path(&request(pid, &["Format", "Font", "Hide Fonts"]), deadline());
}

#[test]
#[ignore = "drives TextEdit; run on a Mac with --ignored"]
fn a_disabled_menu_item_is_refused_with_nothing_sent() {
    let adapter = MacOSAdapter::new();
    let (pid, _) = open_fixture(&adapter);
    adapter
        .press_menu_path(&request(pid, &["File", "New"]), deadline())
        .unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let refused = adapter
        .press_menu_path(&request(pid, &["Edit", "Undo"]), deadline())
        .unwrap_err();
    assert_eq!(refused.disposition, DeliverySemantics::not_delivered());
    assert_eq!(refused.details.unwrap()["kind"], "target_disabled");
}

#[test]
#[ignore = "drives TextEdit; run on a Mac with --ignored"]
fn select_text_needs_context_for_a_repeat_and_selects_the_one_it_names() {
    let adapter = MacOSAdapter::new();
    let (_, window) = open_fixture(&adapter);
    let resolution = resolve_query(
        &adapter,
        &LocatorQuery {
            identity: IdentityPredicate {
                role: Some("textfield".into()),
                value: Some(FIXTURE_TEXT.into()),
                ..Default::default()
            },
            exact: true,
            ..Default::default()
        },
        ObservationRoot::Window(&window),
        &LocatorResolveRequest {
            selection: LocatorSelection::First,
            deadline: deadline(),
            max_raw_depth: 50,
            materialization: LocatorMaterialization::SelectedMatches,
            surface: None,
        },
    )
    .unwrap();
    let ref_id = resolution.matches[0].data.ref_id.as_deref().unwrap();
    let entry = resolution
        .refmap
        .as_ref()
        .unwrap()
        .get(ref_id)
        .unwrap()
        .clone();
    let handle = adapter.resolve_element_strict(&entry, deadline()).unwrap();

    let repeat = SelectTextRequest {
        text: "alpha".into(),
        before: None,
        after: None,
    };
    let ambiguous = adapter
        .select_text(&handle, &repeat, deadline())
        .unwrap_err();
    assert_eq!(ambiguous.code, ErrorCode::AmbiguousTarget);
    assert_eq!(ambiguous.disposition, DeliverySemantics::not_delivered());

    let second = SelectTextRequest {
        after: Some("gamma".into()),
        ..repeat
    };
    let result = adapter.select_text(&handle, &second, deadline()).unwrap();
    assert_eq!(
        result.disposition(),
        DeliverySemantics::delivered_verified()
    );
    assert_eq!(
        adapter.get_text_selection(&handle, deadline()).unwrap(),
        Some(11..16)
    );
}
